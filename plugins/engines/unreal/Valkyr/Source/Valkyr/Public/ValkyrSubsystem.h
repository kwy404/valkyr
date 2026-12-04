#pragma once
#include "CoreMinimal.h"
#include "Subsystems/GameInstanceSubsystem.h"
#include "ValkyrSubsystem.generated.h"

DECLARE_DYNAMIC_MULTICAST_DELEGATE_FourParams(FValkyrVerdict, const FString&, PlayerId, const FString&, Action, const FString&, Reason, bool, bEnforce);

/** Server only. Reads Saved/Config/valkyr.ini ([Valkyr] section), batches events, signs and posts them,
 *  polls verdicts and raises OnVerdict on the game thread. Call from your GameMode on the server. */
UCLASS()
class VALKYR_API UValkyrSubsystem : public UGameInstanceSubsystem
{
	GENERATED_BODY()
public:
	virtual bool ShouldCreateSubsystem(UObject* Outer) const override;
	virtual void Initialize(FSubsystemCollectionBase& Collection) override;
	virtual void Deinitialize() override;

	/** Stable account id to the u64 id (decimal string). Use the Steam id unchanged. */
	UFUNCTION(BlueprintPure, Category = "Valkyr") static FString PlayerId(const FString& Account);
	UFUNCTION(BlueprintCallable, Category = "Valkyr") void Frame(const FString& Player, FVector Pos, float Yaw, float Pitch, bool bOnGround);
	UFUNCTION(BlueprintCallable, Category = "Valkyr") void Shot(const FString& Player, int32 Weapon, float Yaw, float Pitch, const FString& Target, const FString& Bone);
	UFUNCTION(BlueprintCallable, Category = "Valkyr") void Economy(const FString& Player, const FString& Resource, float Delta, float Balance, const FString& Reason);
	UFUNCTION(BlueprintCallable, Category = "Valkyr") void Chat(const FString& Player, int32 Length);

	UPROPERTY(BlueprintAssignable, Category = "Valkyr") FValkyrVerdict OnVerdict;

private:
	void Push(TSharedPtr<FJsonObject> Ev);
	bool FlushTick(float Dt);
	bool PollTick(float Dt);
	void Send(TArray<TSharedPtr<FJsonValue>> Batch, int32 Attempt);
	void Handle(const FString& Body, const FString& Key);
	FString Sign(const FString& Body) const;
	void AddHeaders(TSharedRef<class IHttpRequest, ESPMode::ThreadSafe> Req, const FString& Body) const;

	FString BaseUrl, ApiKey, Secret, MatchId, MinAction;
	bool bEnforce = false;
	float FrameHz = 4.f;
	int32 BatchSize = 50, MaxQueue = 5000, MaxAttempts = 5;
	int64 Cursor = 0;
	int64 Dropped = 0;
	TArray<TSharedPtr<FJsonObject>> Queue;
	TMap<FString, double> LastFrame;
	TMap<FString, int64> Seq;
	FTSTicker::FDelegateHandle FlushHandle, PollHandle;
};
