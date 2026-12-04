#include "ValkyrSubsystem.h"
#include "HttpModule.h"
#include "Interfaces/IHttpRequest.h"
#include "Interfaces/IHttpResponse.h"
#include "Dom/JsonObject.h"
#include "Serialization/JsonSerializer.h"
#include "Serialization/JsonWriter.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/Paths.h"
#include "Containers/Ticker.h"
#include "Engine/GameInstance.h"
#include "Engine/World.h"
#include <openssl/hmac.h>
#include <openssl/evp.h>

static const TCHAR* Actions[] = { TEXT("none"), TEXT("log"), TEXT("review"), TEXT("shadow_queue"), TEXT("kick"), TEXT("restrict"), TEXT("ban") };
static int32 Rank(const FString& A) { for (int32 i = 0; i < 7; i++) if (A == Actions[i]) return i; return 0; }
static int64 NowMs() { return FDateTime::UtcNow().ToUnixTimestamp() * 1000 + FDateTime::UtcNow().GetMillisecond(); }

bool UValkyrSubsystem::ShouldCreateSubsystem(UObject* Outer) const
{
	UGameInstance* GI = Cast<UGameInstance>(Outer);
	return IsRunningDedicatedServer() && GI != nullptr;
}

void UValkyrSubsystem::Initialize(FSubsystemCollectionBase& Collection)
{
	Super::Initialize(Collection);
	const FString Ini = FPaths::ProjectSavedDir() / TEXT("Config/valkyr.ini");
	FConfigFile Cfg;
	Cfg.Read(Ini);
	auto Get = [&](const TCHAR* K, const TCHAR* D) { FString V; return Cfg.GetString(TEXT("Valkyr"), K, V) ? V : FString(D); };
	BaseUrl = Get(TEXT("base_url"), TEXT("http://127.0.0.1:7420"));
	ApiKey = Get(TEXT("api_key"), TEXT("change-me"));
	Secret = Get(TEXT("signing_secret"), TEXT(""));
	MatchId = Get(TEXT("match_id"), TEXT("unreal-main"));
	MinAction = Get(TEXT("min_action"), TEXT("review"));
	bEnforce = Get(TEXT("enforce"), TEXT("false")).ToBool();
	FrameHz = FCString::Atof(*Get(TEXT("frame_hz"), TEXT("4")));
	BatchSize = FCString::Atoi(*Get(TEXT("batch_size"), TEXT("50")));
	FlushHandle = FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateUObject(this, &UValkyrSubsystem::FlushTick), 0.5f);
	PollHandle = FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateUObject(this, &UValkyrSubsystem::PollTick), 2.0f);
}

void UValkyrSubsystem::Deinitialize()
{
	FTSTicker::GetCoreTicker().RemoveTicker(FlushHandle);
	FTSTicker::GetCoreTicker().RemoveTicker(PollHandle);
	Super::Deinitialize();
}

FString UValkyrSubsystem::PlayerId(const FString& Account)
{
	if (Account.IsNumeric()) return Account;
	uint64 H = 0xcbf29ce484222325ULL;
	FTCHARToUTF8 U8(*Account);
	for (int32 i = 0; i < U8.Length(); i++) { H ^= (uint8)U8.Get()[i]; H *= 0x100000001b3ULL; }
	return FString::Printf(TEXT("%llu"), H);
}

static TSharedPtr<FJsonObject> Ev(const TCHAR* Type, const FString& Player)
{
	TSharedPtr<FJsonObject> O = MakeShared<FJsonObject>();
	O->SetStringField(TEXT("type"), Type);
	if (!Player.IsEmpty()) O->SetStringField(TEXT("__player"), Player); // quoted back to a bare number on send
	O->SetNumberField(TEXT("server_time_ms"), (double)NowMs());
	return O;
}

void UValkyrSubsystem::Push(TSharedPtr<FJsonObject> E)
{
	if (Queue.Num() >= MaxQueue) { Queue.RemoveAt(0); Dropped++; }
	Queue.Add(E);
}

void UValkyrSubsystem::Frame(const FString& Player, FVector P, float Yaw, float Pitch, bool bOnGround)
{
	const double Now = FPlatformTime::Seconds();
	double* Last = LastFrame.Find(Player);
	if (Last && Now - *Last < 1.0 / FrameHz) return;
	LastFrame.Add(Player, Now);
	TSharedPtr<FJsonObject> E = Ev(TEXT("frame"), Player);
	E->SetNumberField(TEXT("seq"), (double)(Seq.FindOrAdd(Player)++));
	E->SetNumberField(TEXT("client_time_ms"), (double)NowMs());
	TSharedPtr<FJsonObject> Pos = MakeShared<FJsonObject>();
	// Unreal: z up, cm. Valkyr: y up, m.
	Pos->SetNumberField(TEXT("x"), P.X / 100.0); Pos->SetNumberField(TEXT("y"), P.Z / 100.0); Pos->SetNumberField(TEXT("z"), P.Y / 100.0);
	E->SetObjectField(TEXT("position"), Pos);
	E->SetNumberField(TEXT("yaw"), Yaw); E->SetNumberField(TEXT("pitch"), Pitch);
	E->SetBoolField(TEXT("on_ground"), bOnGround); E->SetBoolField(TEXT("jump"), false);
	Push(E);
}

void UValkyrSubsystem::Shot(const FString& Player, int32 Weapon, float Yaw, float Pitch, const FString& Target, const FString& Bone)
{
	TSharedPtr<FJsonObject> E = Ev(TEXT("shot"), Player);
	E->SetNumberField(TEXT("client_time_ms"), (double)NowMs());
	E->SetNumberField(TEXT("weapon"), Weapon); E->SetNumberField(TEXT("yaw"), Yaw); E->SetNumberField(TEXT("pitch"), Pitch);
	E->SetNumberField(TEXT("latency_ms"), 0);
	if (!Target.IsEmpty()) { E->SetStringField(TEXT("__target"), Target); E->SetStringField(TEXT("bone"), Bone); }
	Push(E);
}

void UValkyrSubsystem::Economy(const FString& Player, const FString& Resource, float Delta, float Balance, const FString& Reason)
{
	TSharedPtr<FJsonObject> E = Ev(TEXT("economy"), Player);
	E->SetStringField(TEXT("resource"), Resource); E->SetNumberField(TEXT("delta"), Delta);
	E->SetNumberField(TEXT("balance"), Balance); E->SetStringField(TEXT("reason"), Reason);
	Push(E);
}

void UValkyrSubsystem::Chat(const FString& Player, int32 Length) { Economy(Player, TEXT("chat_messages"), 1, 0, FString::Printf(TEXT("len=%d"), Length)); }

FString UValkyrSubsystem::Sign(const FString& Body) const
{
	const FString T = FString::Printf(TEXT("%lld"), NowMs());
	FTCHARToUTF8 Key(*Secret), Msg(*(T + TEXT(".") + Body));
	uint8 Out[EVP_MAX_MD_SIZE]; unsigned int Len = 0;
	HMAC(EVP_sha256(), Key.Get(), Key.Length(), (const uint8*)Msg.Get(), Msg.Length(), Out, &Len);
	return FString::Printf(TEXT("t=%s,v1=%s"), *T, *BytesToHex(Out, Len).ToLower());
}

void UValkyrSubsystem::AddHeaders(TSharedRef<IHttpRequest, ESPMode::ThreadSafe> Req, const FString& Body) const
{
	Req->SetHeader(TEXT("Authorization"), TEXT("Bearer ") + ApiKey);
	Req->SetHeader(TEXT("Content-Type"), TEXT("application/json"));
	if (!Secret.IsEmpty()) Req->SetHeader(TEXT("Valkyr-Signature"), Sign(Body));
}

bool UValkyrSubsystem::FlushTick(float)
{
	if (Queue.Num() == 0) return true;
	TArray<TSharedPtr<FJsonValue>> Batch;
	const int32 N = FMath::Min(BatchSize, Queue.Num());
	for (int32 i = 0; i < N; i++) Batch.Add(MakeShared<FJsonValueObject>(Queue[i]));
	Queue.RemoveAt(0, N);
	Send(Batch, 1);
	return true;
}

void UValkyrSubsystem::Send(TArray<TSharedPtr<FJsonValue>> Batch, int32 Attempt)
{
	TSharedPtr<FJsonObject> Root = MakeShared<FJsonObject>();
	Root->SetArrayField(TEXT("events"), Batch);
	FString Body;
	TSharedRef<TJsonWriter<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>> W = TJsonWriterFactory<TCHAR, TCondensedJsonPrintPolicy<TCHAR>>::Create(&Body);
	FJsonSerializer::Serialize(Root.ToSharedRef(), W);
	// ids above 2^53: the DOM only stores doubles, so ids travel as strings and are unquoted here
	Body = Body.Replace(TEXT("\"__player\":\""), TEXT("\"player\":\""));
	Body = Body.Replace(TEXT("\"__target\":\""), TEXT("\"target\":\""));
	{
		FString Out; int32 i = 0;
		while (i < Body.Len())
		{
			int32 P = Body.Find(TEXT("\"player\":\""), ESearchCase::CaseSensitive, ESearchDir::FromStart, i);
			int32 T = Body.Find(TEXT("\"target\":\""), ESearchCase::CaseSensitive, ESearchDir::FromStart, i);
			int32 Hit = (P == INDEX_NONE) ? T : (T == INDEX_NONE ? P : FMath::Min(P, T));
			if (Hit == INDEX_NONE) { Out += Body.Mid(i); break; }
			int32 Q1 = Body.Find(TEXT("\""), ESearchCase::CaseSensitive, ESearchDir::FromStart, Hit + 9) + 1;
			int32 Q2 = Body.Find(TEXT("\""), ESearchCase::CaseSensitive, ESearchDir::FromStart, Q1);
			Out += Body.Mid(i, Q1 - 1 - i) + Body.Mid(Q1, Q2 - Q1);
			i = Q2 + 1;
		}
		Body = Out;
	}
	TSharedRef<IHttpRequest, ESPMode::ThreadSafe> Req = FHttpModule::Get().CreateRequest();
	Req->SetURL(BaseUrl + TEXT("/v1/matches/") + MatchId + TEXT("/events"));
	Req->SetVerb(TEXT("POST"));
	AddHeaders(Req, Body);
	Req->SetContentAsString(Body);
	TWeakObjectPtr<UValkyrSubsystem> Self(this);
	Req->OnProcessRequestComplete().BindLambda([Self, Batch, Attempt](FHttpRequestPtr, FHttpResponsePtr Resp, bool bOk) {
		if (!Self.IsValid()) return;
		const int32 Code = Resp.IsValid() ? Resp->GetResponseCode() : 0;
		if (!bOk || Code >= 500 || Code == 429)
		{
			if (Attempt < Self->MaxAttempts)
			{
				const float Delay = 0.5f * FMath::Pow(2.f, (float)(Attempt - 1));
				FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([Self, Batch, Attempt](float) { if (Self.IsValid()) Self->Send(Batch, Attempt + 1); return false; }), Delay);
			}
			else Self->Dropped += Batch.Num();
		}
		else if (Code == 200) Self->Handle(Resp->GetContentAsString(), TEXT("verdicts"));
	});
	Req->ProcessRequest();
}

bool UValkyrSubsystem::PollTick(float)
{
	TSharedRef<IHttpRequest, ESPMode::ThreadSafe> Req = FHttpModule::Get().CreateRequest();
	Req->SetURL(BaseUrl + FString::Printf(TEXT("/v1/actions?since=%lld"), Cursor));
	Req->SetVerb(TEXT("GET"));
	Req->SetHeader(TEXT("Authorization"), TEXT("Bearer ") + ApiKey);
	TWeakObjectPtr<UValkyrSubsystem> Self(this);
	Req->OnProcessRequestComplete().BindLambda([Self](FHttpRequestPtr, FHttpResponsePtr Resp, bool bOk) {
		if (Self.IsValid() && bOk && Resp.IsValid() && Resp->GetResponseCode() == 200) Self->Handle(Resp->GetContentAsString(), TEXT("actions"));
	});
	Req->ProcessRequest();
	return true;
}

void UValkyrSubsystem::Handle(const FString& BodyIn, const FString& Key)
{
	// quote bare player ids so the DOM parser does not round them through a double
	FString Body = BodyIn;
	{
		FString Out; int32 i = 0;
		while (true)
		{
			int32 P = Body.Find(TEXT("\"player\":"), ESearchCase::CaseSensitive, ESearchDir::FromStart, i);
			if (P == INDEX_NONE) { Out += Body.Mid(i); break; }
			int32 S = P + 9; Out += Body.Mid(i, S - i);
			int32 E = S; while (E < Body.Len() && FChar::IsDigit(Body[E])) E++;
			if (E > S) Out += TEXT("\"") + Body.Mid(S, E - S) + TEXT("\""); i = E;
		}
		Body = Out;
	}
	TSharedPtr<FJsonObject> Root;
	if (!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Body), Root) || !Root.IsValid()) return;
	const TArray<TSharedPtr<FJsonValue>>* Arr;
	if (!Root->TryGetArrayField(Key, Arr)) return;
	for (const TSharedPtr<FJsonValue>& V : *Arr)
	{
		const TSharedPtr<FJsonObject> O = V->AsObject();
		if (!O.IsValid()) continue;
		const FString Action = O->GetStringField(TEXT("action"));
		if (Rank(Action) < Rank(MinAction)) continue;
		double Id = 0; if (O->TryGetNumberField(TEXT("id"), Id)) Cursor = FMath::Max<int64>(Cursor, (int64)Id);
		OnVerdict.Broadcast(O->GetStringField(TEXT("player")), Action, O->HasField(TEXT("reason")) ? O->GetStringField(TEXT("reason")) : FString(), bEnforce);
	}
}
