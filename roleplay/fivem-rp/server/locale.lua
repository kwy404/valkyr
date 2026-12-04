-- Messages. Config.locale picks the language; add yours by copying a block.
Locale = {
  pt = {
    kick = 'Voce foi removido pelo sistema anti-cheat.',
    banned = 'Voce esta banido deste servidor. Motivo: %s',
    banned_until = 'Voce esta banido ate %s. Motivo: %s',
    alert_title = 'Alerta Valkyr',
    field_player = 'Jogador', field_rule = 'Regra', field_detail = 'Detalhe', field_severity = 'Gravidade',
    field_action = 'Acao', field_source = 'Origem',
    src_firewall = 'firewall de eventos', src_state = 'checagem de estado', src_entity = 'entidades',
    src_economy = 'economia', src_valkyr = 'servidor Valkyr', src_honeypot = 'armadilha',
    act_logged = 'registrado', act_kicked = 'removido', act_banned = 'banido', act_review = 'revisao',
    act_shadow = 'fila sombra', act_restricted = 'restrito',
    admin_msg = '[Valkyr] %s (%s): %s',
    txadmin_ban = 'txAdmin: banimento de %s por %s. Motivo: %s',
    txadmin_warn = 'txAdmin: aviso para %s por %s. Motivo: %s',
    status = 'Valkyr: %d eventos enviados, %d descartados, %d chamadas bloqueadas.',
    unban_ok = 'Banimento removido.', unban_none = 'Nenhum banimento encontrado.',
  },
  en = {
    kick = 'You were removed by the anti-cheat system.',
    banned = 'You are banned from this server. Reason: %s',
    banned_until = 'You are banned until %s. Reason: %s',
    alert_title = 'Valkyr alert',
    field_player = 'Player', field_rule = 'Rule', field_detail = 'Detail', field_severity = 'Severity',
    field_action = 'Action', field_source = 'Source',
    src_firewall = 'event firewall', src_state = 'state check', src_entity = 'entities',
    src_economy = 'economy', src_valkyr = 'Valkyr server', src_honeypot = 'honeypot',
    act_logged = 'logged', act_kicked = 'kicked', act_banned = 'banned', act_review = 'review',
    act_shadow = 'shadow queue', act_restricted = 'restricted',
    admin_msg = '[Valkyr] %s (%s): %s',
    txadmin_ban = 'txAdmin: ban of %s by %s. Reason: %s',
    txadmin_warn = 'txAdmin: warning for %s by %s. Reason: %s',
    status = 'Valkyr: %d events sent, %d dropped, %d calls blocked.',
    unban_ok = 'Ban removed.', unban_none = 'No ban found.',
  },
  es = {
    kick = 'Fuiste expulsado por el sistema anti-cheat.',
    banned = 'Estas baneado de este servidor. Motivo: %s',
    banned_until = 'Estas baneado hasta %s. Motivo: %s',
    alert_title = 'Alerta Valkyr',
    field_player = 'Jugador', field_rule = 'Regla', field_detail = 'Detalle', field_severity = 'Gravedad',
    field_action = 'Accion', field_source = 'Origen',
    src_firewall = 'firewall de eventos', src_state = 'chequeo de estado', src_entity = 'entidades',
    src_economy = 'economia', src_valkyr = 'servidor Valkyr', src_honeypot = 'trampa',
    act_logged = 'registrado', act_kicked = 'expulsado', act_banned = 'baneado', act_review = 'revision',
    act_shadow = 'cola sombra', act_restricted = 'restringido',
    admin_msg = '[Valkyr] %s (%s): %s',
    txadmin_ban = 'txAdmin: ban de %s por %s. Motivo: %s',
    txadmin_warn = 'txAdmin: aviso para %s por %s. Motivo: %s',
    status = 'Valkyr: %d eventos enviados, %d descartados, %d llamadas bloqueadas.',
    unban_ok = 'Ban eliminado.', unban_none = 'No se encontro ningun ban.',
  },
}

function L(key, ...)
  local t = Locale[Config.locale] or Locale.en
  local s = t[key] or Locale.en[key] or key
  if select('#', ...) > 0 then return string.format(s, ...) end
  return s
end
