---
title: Privacidade
description: O que o valkyr coleta, onde fica armazenado, o que nunca sai da máquina do jogador e por quanto tempo tudo é guardado. Para jogadores e donos de servidor.
---

O valkyr foi feito para julgar o que um servidor de jogo já sabe, não para olhar dentro do computador dos jogadores.

## Para jogadores

- **A maior parte do valkyr roda no servidor de jogo.** Ele lê o seu movimento, a sua mira, os seus tiros e a economia dentro do jogo, os mesmos dados de que o servidor precisa para rodar o jogo.
- **Nada é instalado no seu computador** pelo valkyr-server nem pelas bridges de jogos. Nada roda com privilégios de administrador.
- **Se um jogo incluir o SDK de cliente opcional,** ele envia uma lista curta e fixa de sinais, listada abaixo, e mais nada.
- **Nenhum id de hardware, nenhum nome de usuário, nenhuma lista de processos, nenhuma captura de tela.** Nem pelo servidor, nem pelo SDK de cliente.
- **Você pode perguntar por quê.** Todo veredito informa a regra, os números e os limites. Um jogador banido pode recorrer.

## O que o servidor armazena

| Dado | Onde | Por quanto tempo |
|---|---|---|
| Ids de jogador escolhidos pelo jogo | Armazenamento do dono do servidor | Enquanto o jogador tiver confiança, registros de moderação ou casos abertos |
| Confiança e as evidências por trás dela | Idem | A evidência decai com uma meia vida; os registros ficam até serem removidos |
| Banimentos, avisos, kicks, recursos | Idem | Até serem revogados ou removidos pelo operador |
| Log de auditoria | Idem | Conforme a política de retenção do operador |
| Vínculos entre contas (opt in) | Idem, como hashes com salt | `retention_days`, 180 por padrão |

O dono do servidor roda o valkyr nas próprias máquinas. O projeto valkyr não recebe nada: não há telemetria, nem servidor de licenças, nem serviço em nuvem.

## Vínculos entre contas são opt in

Vincular contas (para checagens de smurf e de evasão de banimento) vem desligado por padrão. Quando um jogo ativa esse recurso, os identificadores são armazenados só como hashes misturados com um salt secreto por instalação, contas que não aparecem há `retention_days` são esquecidas, e o jogo decide quais tipos de identificador envia.

## O SDK de cliente

Quando um jogo usa o [valkyr-client](doc:client-sdk), esta é a lista completa do que um heartbeat pode conter, tirada da documentação da crate:

@include crates/valkyr-client/src/lib.rs lines=29-50 strip=//! title=what the client sends lang=text

Dois sinais são opt in: hashes de nomes de arquivos de módulos inesperados e títulos, em hash, de janelas que cobrem o jogo. Os títulos em si nunca são enviados e os hashes usam salt por sessão, então não podem ser rastreados entre sessões.

## A camada guard opcional e a camada de kernel

A camada separada valkyr-guard e o sensor de kernel opcional dela observam o processo do jogo em busca de adulteração. Nomes locais (caminhos de módulos, nomes de processos, classes de janela) nunca saem da máquina em texto puro: um achado leva um id do pacote assinado ou um hash com salt por sessão. A camada de kernel precisa do consentimento do jogador e fica desligada a menos que o jogo peça.

## Para donos de servidor

Você é o controlador dos dados que o seu servidor valkyr armazena. Avise os seus jogadores que você usa um anti-cheat, o que ele observa e como eles podem recorrer. Mantenha chaves, salts e a senha do banco de dados em sigilo, e escolha uma política de retenção para o log de auditoria que esteja de acordo com a lei que se aplica a você.
