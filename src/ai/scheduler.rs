//! Motor de Agendamentos (Automações) da Área de IA do Solas.
//!
//! Inspirado nas automações do OpenAI Codex e nas tarefas agendadas do Claude Code:
//! - Suporta Intervalo (min/h/dias), Diário, Semanal (dias específicos), Mensal, Execução Única e Cron 5-campos
//! - Persistência local em `<data>/ai/schedules.json` com histórico das últimas 30 execuções por tarefa
//! - Cálculo exato em horário local (via Win32 `GetLocalTime` / `GetSystemTime`)
//! - Memória entre execuções (`session_mode`: `"new"` ou `"reuse"`) + modo de permissão (`"agent"` | `"readonly"`)

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_RUN_HISTORY: usize = 30;

fn default_true() -> bool {
    true
}
fn default_perm_mode() -> String {
    "agent".to_string()
}
fn default_session_mode() -> String {
    "new".to_string()
}
fn default_effort() -> String {
    "medium".to_string()
}
fn default_schedule_kind() -> String {
    "daily".to_string()
}
fn default_interval_value() -> u64 {
    30
}
fn default_interval_unit() -> String {
    "minutes".to_string()
}
fn default_time_hhmm() -> String {
    "09:00".to_string()
}
fn default_day_of_month() -> u8 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleSpec {
    /// "interval" | "daily" | "weekly" | "monthly" | "once" | "cron"
    #[serde(default = "default_schedule_kind")]
    pub kind: String,
    #[serde(default = "default_interval_value")]
    pub interval_value: u64,
    /// "minutes" | "hours" | "days"
    #[serde(default = "default_interval_unit")]
    pub interval_unit: String,
    /// "HH:MM" (24h, horário local)
    #[serde(default = "default_time_hhmm")]
    pub time_hhmm: String,
    /// 0 = Dom, 1 = Seg, ..., 6 = Sáb
    #[serde(default)]
    pub days_of_week: Vec<u8>,
    /// 1..=31
    #[serde(default = "default_day_of_month")]
    pub day_of_month: u8,
    /// Unix timestamp (segundos) para kind == "once"
    #[serde(default)]
    pub once_at: Option<u64>,
    /// Expressão cron 5 campos: "min hour dom month dow"
    #[serde(default)]
    pub cron_expr: String,
    /// kind == "event": o que dispara (ver triggers.rs)
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub event: serde_json::Value,
}

impl Default for ScheduleSpec {
    fn default() -> Self {
        Self {
            kind: default_schedule_kind(),
            interval_value: default_interval_value(),
            interval_unit: default_interval_unit(),
            time_hhmm: default_time_hhmm(),
            days_of_week: vec![1, 2, 3, 4, 5],
            day_of_month: 1,
            once_at: None,
            cron_expr: "0 9 * * 1-5".to_string(),
            event: serde_json::Value::Null,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledRunRecord {
    pub id: String,
    pub started_at: u64,
    pub finished_at: u64,
    pub duration_ms: u64,
    /// "ok" | "error" | "stopped"
    pub status: String,
    /// "schedule" | "manual"
    pub trigger: String,
    #[serde(default)]
    pub conv_id: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub tokens_in: u64,
    #[serde(default)]
    pub tokens_out: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledTask {
    pub id: String,
    pub name: String,
    pub prompt: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub schedule: ScheduleSpec,
    /// Agente dono: a tarefa roda com o SOUL, a memória e o cérebro dele (vazio = tarefa comum).
    #[serde(default)]
    pub agent_id: String,
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_effort")]
    pub effort: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub cwd: String,
    /// "agent" | "readonly"
    #[serde(default = "default_perm_mode")]
    pub perm_mode: String,
    /// "new" (nova conversa por execução) | "reuse" (mesma conversa / memória contínua)
    #[serde(default = "default_session_mode")]
    pub session_mode: String,
    #[serde(default)]
    pub persistent_conv_id: String,
    #[serde(default = "default_true")]
    pub notify_on_done: bool,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub last_run_at: Option<u64>,
    #[serde(default)]
    pub next_run_at: Option<u64>,
    /// "" | "running" | "ok" | "error" | "stopped"
    #[serde(default)]
    pub last_status: String,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_conv_id: Option<String>,
    #[serde(default)]
    pub run_count: u64,
    #[serde(default)]
    pub runs: Vec<ScheduledRunRecord>,
}

// ───────────────────────────── persistência ─────────────────────────────

pub fn load_schedules(base_dir: &Path) -> Vec<ScheduledTask> {
    let p = base_dir.join("schedules.json");
    let Some(raw) = crate::store::read(&p) else {
        return Vec::new();
    };
    let mut list: Vec<ScheduledTask> = serde_json::from_str(&raw).unwrap_or_default();
    let now = now_secs();
    for t in &mut list {
        if t.last_status == "running" {
            t.last_status = "stopped".to_string();
        }
        if t.enabled {
            // Se next_run_at já ficou muito no passado (ex.: app fechado), recalcula próximo horário futuro
            // (para "once", mantém expirado como desativado se já passou mais de 24h, ou dispara se recente)
            if t.schedule.kind == "once" {
                if let Some(at) = t.schedule.once_at {
                    if at + 300 < now {
                        t.enabled = false;
                        t.next_run_at = None;
                    } else {
                        t.next_run_at = Some(at);
                    }
                } else {
                    t.enabled = false;
                    t.next_run_at = None;
                }
            } else {
                t.next_run_at = compute_next_run(&t.schedule, now);
            }
        } else {
            t.next_run_at = None;
        }
    }
    list
}

pub fn save_schedules(base_dir: &Path, tasks: &[ScheduledTask]) {
    super::server::mark_schedules_dirty();
    let p = base_dir.join("schedules.json");
    if let Ok(s) = serde_json::to_string_pretty(tasks) {
        let _ = crate::store::save(&p, s);
    }
}

// ───────────────────────────── tempo local (Win32) ─────────────────────────────

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Clone, Copy, Debug)]
struct CivilDateTime {
    year: i64,
    month: u8,  // 1..=12
    day: u8,    // 1..=31
    dow: u8,    // 0=Sun..6=Sat
    hour: u8,   // 0..=23
    minute: u8, // 0..=59
}

fn days_from_civil(y: i64, m: u8, d: u8) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn civil_from_days(z: i64) -> (i64, u8, u8, u8) {
    let dow = (z + 4).rem_euclid(7) as u8;
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d, dow)
}

fn secs_from_civil(y: i64, m: u8, d: u8, h: u8, min: u8, s: u8) -> i64 {
    days_from_civil(y, m, d) * 86_400 + h as i64 * 3600 + min as i64 * 60 + s as i64
}

fn civil_from_secs(secs: i64) -> CivilDateTime {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day, dow) = civil_from_days(days);
    CivilDateTime {
        year,
        month,
        day,
        dow,
        hour: (rem / 3600) as u8,
        minute: ((rem % 3600) / 60) as u8,
    }
}

fn days_in_month(y: i64, m: u8) -> u8 {
    let leap = (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if leap { 29 } else { 28 },
        _ => 30,
    }
}

/// Offset do fuso local em relação ao UTC em segundos (ex.: BRT = -10800).
pub fn local_utc_offset_secs() -> i64 {
    unsafe {
        let sys = windows::Win32::System::SystemInformation::GetSystemTime();
        let loc = windows::Win32::System::SystemInformation::GetLocalTime();
        let sys_s = secs_from_civil(
            sys.wYear as i64,
            sys.wMonth as u8,
            sys.wDay as u8,
            sys.wHour as u8,
            sys.wMinute as u8,
            sys.wSecond as u8,
        );
        let loc_s = secs_from_civil(
            loc.wYear as i64,
            loc.wMonth as u8,
            loc.wDay as u8,
            loc.wHour as u8,
            loc.wMinute as u8,
            loc.wSecond as u8,
        );
        let diff = loc_s - sys_s;
        // Arredonda para o minuto mais próximo para evitar diferença de 1s entre as chamadas
        ((diff + if diff >= 0 { 30 } else { -30 }) / 60) * 60
    }
}

pub fn format_local_short(ts: u64) -> String {
    let off = local_utc_offset_secs();
    let c = civil_from_secs(ts as i64 + off);
    format!("{:02}/{:02} {:02}:{:02}", c.day, c.month, c.hour, c.minute)
}

fn parse_hhmm(s: &str) -> (u8, u8) {
    let mut parts = s.trim().split(':');
    let h = parts
        .next()
        .and_then(|x| x.parse::<u8>().ok())
        .unwrap_or(9)
        .min(23);
    let m = parts
        .next()
        .and_then(|x| x.parse::<u8>().ok())
        .unwrap_or(0)
        .min(59);
    (h, m)
}

// ───────────────────────────── parser cron 5-campos ─────────────────────────────

struct CronField {
    allowed: Vec<bool>, // indexado diretamente pelo valor (min..=max)
}

impl CronField {
    fn matches(&self, v: u8) -> bool {
        (v as usize) < self.allowed.len() && self.allowed[v as usize]
    }
}

fn parse_cron_field(expr: &str, min: u8, max: u8, map_7_to_0: bool) -> Result<CronField, String> {
    let mut allowed = vec![false; (max as usize) + 1];
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Err("Campo cron vazio".to_string());
    }
    for part in trimmed.split(',') {
        let p = part.trim();
        if p.is_empty() {
            return Err("Item vazio em expressão cron".to_string());
        }
        let (range_part, step) = if let Some((l, r)) = p.split_once('/') {
            let st = r
                .trim()
                .parse::<u8>()
                .map_err(|_| format!("Passo inválido: {}", r))?;
            if st == 0 {
                return Err("Passo cron não pode ser 0".to_string());
            }
            (l.trim(), st)
        } else {
            (p, 1u8)
        };

        let (start, end) = if range_part == "*" {
            (min, max)
        } else if let Some((a, b)) = range_part.split_once('-') {
            let mut sa = a
                .trim()
                .parse::<u8>()
                .map_err(|_| format!("Valor inválido: {}", a))?;
            let mut sb = b
                .trim()
                .parse::<u8>()
                .map_err(|_| format!("Valor inválido: {}", b))?;
            if map_7_to_0 && sa == 7 {
                sa = 0;
            }
            if map_7_to_0 && sb == 7 {
                sb = 0;
            }
            if sa < min || sa > max || sb < min || sb > max {
                return Err(format!("Intervalo fora dos limites ({}..{}): {}", min, max, range_part));
            }
            (sa, sb)
        } else {
            let mut v = range_part
                .parse::<u8>()
                .map_err(|_| format!("Valor inválido: {}", range_part))?;
            if map_7_to_0 && v == 7 {
                v = 0;
            }
            if v < min || v > max {
                return Err(format!("Valor fora dos limites ({}..{}): {}", min, max, v));
            }
            if p.contains('/') {
                (v, max)
            } else {
                (v, v)
            }
        };

        if start <= end {
            let mut cur = start;
            while cur <= end {
                allowed[cur as usize] = true;
                match cur.checked_add(step) {
                    Some(n) => cur = n,
                    None => break,
                }
            }
        } else {
            // Wrap-around (ex.: 5-1 em dias da semana = Sex..Seg)
            let mut cur = start;
            while cur <= max {
                allowed[cur as usize] = true;
                match cur.checked_add(step) {
                    Some(n) => cur = n,
                    None => break,
                }
            }
            let mut cur = min;
            while cur <= end {
                allowed[cur as usize] = true;
                match cur.checked_add(step) {
                    Some(n) => cur = n,
                    None => break,
                }
            }
        }
    }
    if !allowed.iter().any(|&x| x) {
        return Err("Nenhum valor válido no campo cron".to_string());
    }
    Ok(CronField { allowed })
}

pub fn validate_cron(expr: &str) -> Result<(), String> {
    let parts: Vec<&str> = expr.split_whitespace().collect();
    if parts.len() != 5 {
        return Err("Expressão cron precisa de 5 campos: min hora dia mês sem".to_string());
    }
    parse_cron_field(parts[0], 0, 59, false)?;
    parse_cron_field(parts[1], 0, 23, false)?;
    parse_cron_field(parts[2], 1, 31, false)?;
    parse_cron_field(parts[3], 1, 12, false)?;
    parse_cron_field(parts[4], 0, 6, true)?;
    Ok(())
}

fn next_cron_occurrence(expr: &str, after_utc: u64) -> Option<u64> {
    let parts: Vec<&str> = expr.split_whitespace().collect();
    if parts.len() != 5 {
        return None;
    }
    let f_min = parse_cron_field(parts[0], 0, 59, false).ok()?;
    let f_hour = parse_cron_field(parts[1], 0, 23, false).ok()?;
    let f_dom = parse_cron_field(parts[2], 1, 31, false).ok()?;
    let f_mon = parse_cron_field(parts[3], 1, 12, false).ok()?;
    let f_dow = parse_cron_field(parts[4], 0, 6, true).ok()?;

    let dom_star = parts[2].trim() == "*";
    let dow_star = parts[4].trim() == "*";

    let off = local_utc_offset_secs();
    // Começa no próximo minuto cheio após after_utc
    let start_local = ((after_utc as i64 + off) / 60 + 1) * 60;
    let mut c = civil_from_secs(start_local);
    let max_year = c.year + 3;

    while c.year <= max_year {
        if !f_mon.matches(c.month) {
            c.month += 1;
            if c.month > 12 {
                c.month = 1;
                c.year += 1;
            }
            c.day = 1;
            c.hour = 0;
            c.minute = 0;
            let s = secs_from_civil(c.year, c.month, c.day, 0, 0, 0);
            c = civil_from_secs(s);
            continue;
        }

        let dim = days_in_month(c.year, c.month);
        if c.day > dim {
            c.month += 1;
            if c.month > 12 {
                c.month = 1;
                c.year += 1;
            }
            c.day = 1;
            c.hour = 0;
            c.minute = 0;
            let s = secs_from_civil(c.year, c.month, c.day, 0, 0, 0);
            c = civil_from_secs(s);
            continue;
        }

        let day_ok = if dom_star && dow_star {
            true
        } else if dom_star {
            f_dow.matches(c.dow)
        } else if dow_star {
            f_dom.matches(c.day)
        } else {
            // Semântica padrão Vixie cron: OR quando ambos dom e dow são restritos
            f_dom.matches(c.day) || f_dow.matches(c.dow)
        };

        if !day_ok {
            let next_day = secs_from_civil(c.year, c.month, c.day, 0, 0, 0) + 86_400;
            c = civil_from_secs(next_day);
            continue;
        }

        if !f_hour.matches(c.hour) {
            let next_hr = secs_from_civil(c.year, c.month, c.day, c.hour, 0, 0) + 3600;
            c = civil_from_secs(next_hr);
            continue;
        }

        if !f_min.matches(c.minute) {
            let next_min = secs_from_civil(c.year, c.month, c.day, c.hour, c.minute, 0) + 60;
            c = civil_from_secs(next_min);
            continue;
        }

        let local_target = secs_from_civil(c.year, c.month, c.day, c.hour, c.minute, 0);
        let utc_target = local_target - off;
        if utc_target > after_utc as i64 {
            return Some(utc_target as u64);
        }
        let next_min = local_target + 60;
        c = civil_from_secs(next_min);
    }

    None
}

// ───────────────────────────── cálculo da próxima execução ─────────────────────────────

pub fn validate_spec(spec: &ScheduleSpec) -> Result<(), String> {
    match spec.kind.as_str() {
        "interval" => {
            if spec.interval_value == 0 {
                return Err("O intervalo precisa ser maior que zero.".to_string());
            }
            if !matches!(spec.interval_unit.as_str(), "minutes" | "hours" | "days") {
                return Err("Unidade de intervalo inválida.".to_string());
            }
            Ok(())
        }
        "daily" => Ok(()),
        "weekly" => {
            if spec.days_of_week.is_empty() {
                return Err("Selecione pelo menos um dia da semana.".to_string());
            }
            Ok(())
        }
        "monthly" => {
            if spec.day_of_month == 0 || spec.day_of_month > 31 {
                return Err("Dia do mês deve ficar entre 1 e 31.".to_string());
            }
            Ok(())
        }
        "once" => {
            if spec.once_at.is_none() {
                return Err("Escolha a data e o horário para a execução única.".to_string());
            }
            Ok(())
        }
        "cron" => validate_cron(&spec.cron_expr),
        "event" => match spec.event["error"].as_str() {
            Some(e) => Err(e.to_string()),
            None => super::triggers::normalize(&spec.event).map(|_| ()),
        },
        _ => Err("Tipo de agendamento inválido.".to_string()),
    }
}

pub fn compute_next_run(spec: &ScheduleSpec, now_utc: u64) -> Option<u64> {
    match spec.kind.as_str() {
        "interval" => {
            let val = spec.interval_value.max(1);
            let step = match spec.interval_unit.as_str() {
                "hours" => val.saturating_mul(3600),
                "days" => val.saturating_mul(86_400),
                _ => val.saturating_mul(60),
            };
            Some(now_utc.saturating_add(step.max(60)))
        }
        "daily" => {
            let (h, m) = parse_hhmm(&spec.time_hhmm);
            let off = local_utc_offset_secs();
            let c = civil_from_secs(now_utc as i64 + off);
            let today_target = secs_from_civil(c.year, c.month, c.day, h, m, 0) - off;
            if today_target > now_utc as i64 {
                Some(today_target as u64)
            } else {
                Some((today_target + 86_400) as u64)
            }
        }
        "weekly" => {
            if spec.days_of_week.is_empty() {
                return None;
            }
            let (h, m) = parse_hhmm(&spec.time_hhmm);
            let off = local_utc_offset_secs();
            let base = civil_from_secs(now_utc as i64 + off);
            let base_midnight = secs_from_civil(base.year, base.month, base.day, 0, 0, 0);
            for offset_days in 0..=7 {
                let day_s = base_midnight + offset_days * 86_400;
                let c = civil_from_secs(day_s);
                if spec.days_of_week.contains(&c.dow) {
                    let target = secs_from_civil(c.year, c.month, c.day, h, m, 0) - off;
                    if target > now_utc as i64 {
                        return Some(target as u64);
                    }
                }
            }
            None
        }
        "monthly" => {
            let (h, m) = parse_hhmm(&spec.time_hhmm);
            let desired_day = spec.day_of_month.clamp(1, 31);
            let off = local_utc_offset_secs();
            let base = civil_from_secs(now_utc as i64 + off);
            let mut y = base.year;
            let mut mo = base.month;
            for _ in 0..14 {
                let d = desired_day.min(days_in_month(y, mo));
                let target = secs_from_civil(y, mo, d, h, m, 0) - off;
                if target > now_utc as i64 {
                    return Some(target as u64);
                }
                mo += 1;
                if mo > 12 {
                    mo = 1;
                    y += 1;
                }
            }
            None
        }
        "once" => spec.once_at.filter(|&at| at > now_utc),
        "cron" => next_cron_occurrence(&spec.cron_expr, now_utc),
        _ => None,
    }
}
