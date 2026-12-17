//! An agent at the window's door (ADR-0017): what `pbo mcp` asks for arrives here over a pipe and is answered by the window,
//! which has the rights, shows everything that happens and can be stopped by hand.
//!
//! One switch decides. Off, the agent can read; on, it can do what a person can do in the window. The switch is a field of the
//! running window and nothing else: no message turns it, and it is in no file, because an agent runs as the same user and could
//! write either. It is off at every start. Whatever is asked for goes through the same functions as a click, so the range of the
//! values, the read-back and "one run at a time" hold here as well.

use super::*;
use pbo_os::pipe::{self, Handler};
use serde_json::{json, Map, Value};

/// The pipe an agent reaches the window on. The helper's pipes have names of their own.
pub const AGENT_PIPE: &str = "agent";

/// What a changing request is answered while the switch is off.
pub const SWITCH_OFF: &str = "The agent switch in the PboStudio window is off, so the agent may read but not change or start anything. Only the person at the computer can turn it on: ask them to turn on the switch AGENT at the top right of the window.";

/// One question, and where its answer goes.
pub(super) struct Request {
    message: String,
    reply: mpsc::Sender<String>,
}

struct Door {
    tx: mpsc::Sender<Request>,
    ctx: egui::Context,
}

fn refusal(why: &str) -> String {
    json!({ "ok": false, "error": why }).to_string()
}

impl Handler for Door {
    fn handle(&mut self, message: &str) -> String {
        let (reply, answer) = mpsc::channel();
        let request = Request {
            message: message.to_string(),
            reply,
        };
        if self.tx.send(request).is_err() {
            return refusal("the window is closing");
        }
        // The window sleeps between frames; this wakes it, minimised or not.
        self.ctx.request_repaint();
        answer
            .recv_timeout(Duration::from_secs(40))
            .unwrap_or_else(|_| refusal("the window did not answer in time"))
    }
}

/// The open door: the questions that come in, and the lock that keeps a second window from opening the same one.
pub(super) struct Service {
    rx: Receiver<Request>,
    _lock: os::RunLock,
}

/// Opens the door, if this is the first window that does.
pub(super) fn open(ctx: &egui::Context) -> Option<Service> {
    let lock = os::RunLock::named("PboStudio_Agent")?;
    let (tx, rx) = mpsc::channel();
    let door = Door {
        tx,
        ctx: ctx.clone(),
    };
    std::thread::spawn(move || {
        let _ = pipe::serve(AGENT_PIPE, std::sync::Arc::new(std::sync::Mutex::new(door)));
    });
    Some(Service { rx, _lock: lock })
}

type Answer = Result<Value, String>;

/// A list of core numbers, each of them one of this processor.
fn cores_of(value: &Value, count: usize) -> Result<Vec<usize>, String> {
    let list = value
        .as_array()
        .ok_or("cores is a list of core numbers, for example [0, 3]")?;
    let mut cores = Vec::new();
    for v in list {
        let core = v
            .as_u64()
            .map(|c| c as usize)
            .filter(|c| *c < count)
            .ok_or(format!(
                "there is no core {v}: this processor has {count}, counted from 0"
            ))?;
        if !cores.contains(&core) {
            cores.push(core);
        }
    }
    if cores.is_empty() {
        return Err("cores is empty; leave it out to mean all of them".into());
    }
    // All of them by name is the same as naming none.
    Ok(if cores.len() == count {
        Vec::new()
    } else {
        cores
    })
}

fn whole(value: &Value, what: &str, range: std::ops::RangeInclusive<i64>) -> Result<i64, String> {
    value.as_i64().filter(|n| range.contains(n)).ok_or(format!(
        "{what} takes a whole number from {} to {}",
        range.start(),
        range.end()
    ))
}

/// A field that was given; `null` is the same as leaving it out.
fn given<'a>(m: &'a Value, key: &str) -> Option<&'a Value> {
    m.get(key).filter(|v| !v.is_null())
}

fn yes_no(m: &Value, key: &str) -> Result<Option<bool>, String> {
    match given(m, key) {
        Some(v) => v
            .as_bool()
            .map(Some)
            .ok_or(format!("{key} is true or false")),
        None => Ok(None),
    }
}

impl App {
    /// Answers what has come in since the last frame.
    pub(super) fn answer_agent(&mut self) {
        let Some(service) = &self.agent else {
            return;
        };
        let requests: Vec<Request> = service.rx.try_iter().collect();
        for r in requests {
            let answer = match self.agent_message(&r.message) {
                Ok(mut v) => {
                    v["ok"] = json!(true);
                    v.to_string()
                }
                Err(e) => refusal(&e),
            };
            let _ = r.reply.send(answer);
        }
    }

    pub(super) fn agent_message(&mut self, message: &str) -> Answer {
        let m: Value = serde_json::from_str(message).map_err(|e| format!("not JSON: {e}"))?;
        let kind = m["type"].as_str().unwrap_or("").to_string();
        match kind.as_str() {
            "status" => return Ok(self.agent_status()),
            "plan" => return Ok(json!({ "plan": self.plan.to_toml() })),
            "log" => {
                let lines = whole(&m["lines"], "lines", 1..=400).unwrap_or(100) as usize;
                let text = crate::report::log_tail(&self.store.logs_dir(), lines);
                return Ok(json!({ "log": clip(&text) }));
            }
            _ => {}
        }
        let change: fn(&mut App, &Value) -> Answer = match kind.as_str() {
            "start_auto" => App::agent_start_auto,
            "start_test" => App::agent_start_test,
            "stop" => App::agent_stop,
            "set_values" => App::agent_set_values,
            "restore" => App::agent_restore,
            "settings" => App::agent_settings,
            "setup" => App::agent_setup,
            "forget" => App::agent_forget,
            other => return Err(format!("unknown message type '{other}'")),
        };
        if !self.agent_allowed {
            return Err(SWITCH_OFF.to_string());
        }
        let answer = change(self, &m);
        // The person sees what the agent does, and what it was refused.
        self.agent_acted = Some(Instant::now());
        let what = match &answer {
            Ok(v) => v["done"].as_str().unwrap_or(&kind).to_string(),
            Err(e) => e.clone(),
        };
        self.log.push(format!("agent: {kind}: {what}"));
        let toast = format!("{}: {what}", self.t(Key::AgentName));
        self.say_toast(&toast);
        answer
    }

    /// Everything there is to read, in one answer.
    fn agent_status(&mut self) -> Value {
        let running = Controls::of(&self.state).shows_progress;
        let s = &self.last_sample;
        let view = self.campaign_view();
        let cores: Vec<Value> = self
            .held
            .iter()
            .enumerate()
            .map(|(c, held)| {
                let k = self.knowledge.get(&(c as u32)).copied().unwrap_or_default();
                let rank = self.info.as_ref().and_then(|i| {
                    if i.best == Some(c) {
                        Some("best")
                    } else if i.second == Some(c) {
                        Some("second best")
                    } else {
                        None
                    }
                });
                json!({
                    "core": c,
                    "value": held,
                    "value_when_the_run_began": self.run_from.as_ref().and_then(|f| f.get(c)),
                    "deepest_that_held": k.best_passed,
                    "failed_at": k.worst_failed,
                    "rank": rank,
                    "chosen": self.core_selected(c),
                    "clock_mhz": s.core_clocks.get(c).copied().flatten().map(f32::round),
                })
            })
            .collect();
        let testing = self.current.filter(|_| running).map(|(core, value)| {
            json!({
                "core": core,
                "value": value,
                "seconds": self.test_seconds,
                "seconds_so_far": self.test_began.elapsed().as_secs(),
                "seconds_left_at_most": self.seconds_left(),
                "tests_begun": self.run_tests_begun,
                "tests_in_this_step": (self.run_tests > 0).then_some(self.run_tests),
                "cores_begun": self.run_seen.len(),
                "cores_in_this_step": self.run_cores,
            })
        });
        let ended = match (&self.state, self.auto_end) {
            (_, Some(AutoEnd::Proven)) => {
                Some("Auto is done: every chosen core held under every load")
            }
            (_, Some(AutoEnd::NotProven)) => Some("Auto ended early: the values are not proven"),
            (State::Finished, _) => Some("the run is finished"),
            (State::Halted(HaltReason::StoppedByPerson), _) => Some("the run was stopped"),
            (State::Halted(HaltReason::LimitReached), _) => {
                Some("the run ended because the processor was at its temperature limit")
            }
            (State::Halted(HaltReason::Inconclusive), _) => Some("the run could not test anything"),
            _ => None,
        };
        let setup_needed = view
            .as_ref()
            .is_some_and(|v| v.step.action == campaign::Action::OpenSetup);
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "agent_switch": if self.agent_allowed { "on" } else { "off" },
            "processor": self.info.as_ref().map(|i| json!({
                "name": i.brand,
                "family": i.family_name,
                "checked_on_hardware": i.verified,
                "deepest_value": i.deepest,
                "shallowest_value": i.shallowest,
            })),
            "no_processor_access": self.machine_error,
            "state": pbo_app::wire::state_name(&self.state),
            "started_by_an_agent": running && self.run_by_agent,
            "auto_is_running": running && self.carry.is_some(),
            "auto_step": if running && self.run_phase > 0 { json!(self.run_phase) } else { Value::Null },
            "testing": testing,
            "ended": ended,
            "at_the_temperature_limit": self.throttled.iter().map(|(core, lost)| json!({
                "core": core,
                "clock_lost_mhz": lost,
            })).collect::<Vec<_>>(),
            "advice": pbo_app::text::throttled(Lang::En, &self.throttled),
            "last_lines": self.log.iter().rev().take(6).rev().collect::<Vec<_>>(),
            "cores": cores,
            "readings": {
                "temperature_c": s.temperature,
                "temperature_limit_c": s.temp_limit,
                "power_w": s.ppt_watts,
                "power_limit_w": s.ppt_limit,
                "tdc_a": s.tdc_amps,
                "edc_a": s.edc_amps,
                "core_voltage_v": s.core_volts,
                "fastest_clock_mhz": s.clock_mhz,
            },
            "auto_next": view.filter(|_| !running).map(|v| json!({
                "step": v.phase,
                "name": v.step.stage.name(),
                "cores": v.step.cores,
                "minutes_left_at_most": v.estimate.total_minutes.round(),
            })),
            "settings": {
                "intensity": self.intensity.id(),
                "step": self.auto_search().step_size(),
                "safety": self.plan.guardband,
                "start": self.effective_start(),
                "language": if self.lang == Lang::De { "de" } else { "en" },
                "dark": self.dark,
                "at_the_end_of_auto": self.at_the_end.name(),
                "restore_point": self.restore_point,
                "set_values_at_every_logon": self.logon_task && self.logon_profile,
                "carry_auto_on_after_a_crash": self.logon_continue,
            },
            "setup": {
                "needed": setup_needed,
                "prime95": self.engine_found,
                "ycruncher": self.ycruncher_found,
                "running": self.setup_busy.is_some(),
                "problem": self.setup_problem,
            },
            "rounds_of_the_proof_passed": self.rounds,
            "earlier_result": self.earlier_result().map(|k| json!({
                "values": k.values,
                "proven_cores": k.cores,
                "proven_at": k.at,
                "rounds": k.rounds,
            })),
            "crash_in_daily_use": self.crash.as_ref().map(|c| json!({
                "time_utc": c.time,
                "cores": c.cores.iter().map(|(core, value)| json!({"core": core, "value": value})).collect::<Vec<_>>(),
                "values_are_those_of_that_moment": c.values_known,
            })),
            "memory_mts": self.platform.memory_now,
            "memory_rated_mts": self.platform.memory_rated,
            "another_pbostudio_is_testing": self.elsewhere,
            "last_run_was_cut_off": self.interrupted,
        })
    }

    /// The window has to be at rest; a result on the screen counts as seen.
    fn agent_at_rest(&mut self) -> Result<(), String> {
        if self.info.is_none() {
            return Err(self
                .machine_error
                .clone()
                .unwrap_or("the window has no access to the processor".into()));
        }
        if matches!(self.state, State::Finished | State::Halted(_)) {
            self.dismiss_result();
        }
        if self.state != State::Ready {
            return Err("a run is going on; stop it first (stop)".into());
        }
        if self.elsewhere {
            return Err(
                "another PboStudio is testing right now; wait for it, or stop it there".into(),
            );
        }
        if self.setup_busy.is_some() || self.restore_busy.is_some() {
            return Err("a setup step is still running; ask again in a moment".into());
        }
        if self.pending_continue.is_some() {
            self.cancel_continuation();
        }
        Ok(())
    }

    /// The choices Auto is started with. All of them are read before one is taken, so a mistake changes nothing.
    fn agent_choices(&mut self, m: &Value) -> Result<Vec<String>, String> {
        let count = self.info.as_ref().map_or(0, |i| i.cores);
        let cores = given(m, "cores").map(|v| cores_of(v, count)).transpose()?;
        let intensity = given(m, "intensity")
            .map(|v| {
                v.as_str()
                    .and_then(Intensity::from_id)
                    .ok_or("intensity is fast, normal or thorough")
            })
            .transpose()?;
        let step = given(m, "step")
            .map(|v| whole(v, "step", 1..=i64::from(pbo_core::tuner::MAX_STEP)))
            .transpose()?;
        let safety = given(m, "safety")
            .map(|v| whole(v, "safety", 0..=10))
            .transpose()?;
        let start = given(m, "start")
            .map(|v| whole(v, "start", -30..=-1))
            .transpose()?;
        let end = given(m, "at_the_end")
            .map(|v| {
                v.as_str()
                    .and_then(AtTheEnd::from_name)
                    .ok_or("at_the_end is nothing, keep_proving or shut_down")
            })
            .transpose()?;
        let mut taken = Vec::new();
        if let Some(a) = end {
            taken.push(format!("at the end: {}", a.name()));
            self.at_the_end = a;
        }
        if let Some(c) = cores {
            taken.push(if c.is_empty() {
                "all cores".to_string()
            } else {
                format!("cores {c:?}")
            });
            self.plan.cores = c;
            self.none_selected = false;
        }
        if let Some(i) = intensity {
            taken.push(format!("intensity {}", i.id()));
            self.intensity = i;
        }
        if let Some(n) = step {
            taken.push(format!("step {n}"));
            self.auto_step = Some(n as u32);
        }
        if let Some(n) = safety {
            taken.push(format!("safety {n}"));
            self.plan.guardband = n as i32;
        }
        if let Some(n) = start {
            taken.push(format!("start {n}"));
            self.plan.start = n.unsigned_abs() as u32;
        }
        Ok(taken)
    }

    fn agent_start_auto(&mut self, m: &Value) -> Answer {
        self.agent_at_rest()?;
        self.agent_choices(m)?;
        let view = self.campaign_view().ok_or("no access to the processor")?;
        if view.step.action == campaign::Action::OpenSetup {
            return Err(format!(
                "Auto needs both test programs; missing: {} (setup installs them)",
                crate::autorun::missing_engines().join(", ")
            ));
        }
        if !self.has_cores() {
            return Err("no core is chosen".into());
        }
        let minutes = view.estimate.total_minutes.round();
        self.begin_auto();
        if self.state == State::Ready {
            return Err("Auto did not start".into());
        }
        self.run_by_agent = true;
        Ok(json!({
            "done": format!("Auto started, step {} of 3, {minutes} minutes at most", view.phase),
            "minutes_at_most": minutes,
        }))
    }

    fn agent_start_test(&mut self, m: &Value) -> Answer {
        self.agent_at_rest()?;
        let count = self.info.as_ref().map_or(0, |i| i.cores);
        let mut plan = match (m["list"].as_str(), m["plan"].as_str()) {
            (Some(id), None) => {
                let profile =
                    pbo_core::profiles::by_id(id).ok_or(format!("there is no test list '{id}'"))?;
                Plan::from_profile(&profile, &self.plan)
            }
            (None, Some(text)) => Plan::from_toml(text)?,
            _ => return Err("give either a list or a plan".into()),
        };
        if let Some(v) = given(m, "cores") {
            plan.cores = cores_of(v, count)?;
        } else if let Some(bad) = plan.cores.iter().find(|c| **c >= count) {
            return Err(format!("there is no core {bad}"));
        }
        let needs = |e: Engine| plan.engine == e || plan.then.iter().any(|s| s.engine == e);
        if (needs(Engine::Prime95) && !self.engine_found)
            || (needs(Engine::YCruncher) && !self.ycruncher_found)
        {
            return Err("a test program this needs is not installed (setup installs it)".into());
        }
        // The cores of the plan count, whatever is ticked in the window.
        let ticked = std::mem::replace(&mut self.none_selected, false);
        let command = plan.command_line();
        self.start_with(plan);
        self.none_selected = ticked;
        if self.state == State::Ready {
            return Err("the test did not start".into());
        }
        self.run_by_agent = true;
        Ok(json!({ "done": format!("started: {command}") }))
    }

    fn agent_stop(&mut self, _: &Value) -> Answer {
        if !Controls::of(&self.state).can_stop {
            return Err("nothing is running".into());
        }
        self.stop_run();
        Ok(json!({ "done": "stopping; the test program ends and the values are put back" }))
    }

    fn agent_set_values(&mut self, m: &Value) -> Answer {
        self.agent_at_rest()?;
        let info = self.info.clone().ok_or("no access to the processor")?;
        let wanted = m["values"]
            .as_object()
            .filter(|v| !v.is_empty())
            .ok_or("values names a value for each core, for example {\"0\": -20, \"3\": -25}")?;
        let mut values = Vec::new();
        for (core, value) in wanted {
            let core = core
                .parse::<usize>()
                .ok()
                .filter(|c| *c < info.cores)
                .ok_or(format!("there is no core {core}"))?;
            let range = i64::from(info.deepest)..=i64::from(info.shallowest);
            values.push((core, whole(value, "a value", range)? as i32));
        }
        let mut held = Map::new();
        let mut problems = Vec::new();
        for (core, value) in values {
            self.edit.remove(&core);
            match self.write_core(core, value) {
                Ok(now) => {
                    held.insert(core.to_string(), json!(now));
                    if now != value {
                        problems.push(format!("core {core}: asked for {value}, holds {now}"));
                    }
                }
                Err(e) => problems.push(format!("core {core}: {e}")),
            }
        }
        self.refresh();
        if problems.is_empty() {
            let list = Value::Object(held);
            Ok(json!({ "done": format!("set and read back: {list}"), "held": list }))
        } else {
            Err(problems.join("; "))
        }
    }

    fn agent_restore(&mut self, _: &Value) -> Answer {
        self.agent_at_rest()?;
        self.start_restore();
        Ok(
            json!({ "done": "putting every core back to what it was proven to hold; status shows the values in a moment" }),
        )
    }

    fn agent_settings(&mut self, m: &Value) -> Answer {
        self.agent_at_rest()?;
        let plan = match given(m, "plan") {
            Some(v) => Some(Plan::from_toml(
                v.as_str().ok_or("plan is the text of a plan file")?,
            )?),
            None => None,
        };
        let dark = yes_no(m, "dark")?;
        let every_logon = yes_no(m, "set_values_at_every_logon")?;
        let after_crash = yes_no(m, "carry_auto_on_after_a_crash")?;
        let restore_point = yes_no(m, "restore_point")?;
        let crash = yes_no(m, "remember_the_crash")?;
        if crash.is_some() && self.crash.is_none() {
            return Err(
                "there is no crash to decide about (see crash_in_daily_use in the status)".into(),
            );
        }
        if every_logon.is_some() && after_crash.is_some() {
            return Err("the two logon settings change the same task: one at a time".into());
        }
        let language = match given(m, "language").map(Value::as_str) {
            Some(Some("de")) => Some(Lang::De),
            Some(Some("en")) => Some(Lang::En),
            Some(_) => return Err("language is de or en".into()),
            None => None,
        };
        // The plan first: what is named beside it counts over what it says.
        let mut taken = Vec::new();
        let before = self.plan.clone();
        if let Some(p) = plan {
            taken.push("plan".to_string());
            self.plan = p;
        }
        match self.agent_choices(m) {
            Ok(list) => taken.extend(list),
            Err(e) => {
                self.plan = before;
                return Err(e);
            }
        }
        if let Some(l) = language {
            taken.push("language".into());
            self.lang = l;
        }
        if let Some(d) = dark {
            taken.push("theme".into());
            self.dark = d;
            self.theme_changed = true;
        }
        if let Some(on) = restore_point {
            taken.push(format!("restore point before values are changed: {on}"));
            self.restore_point = on;
        }
        if let Some(remember) = crash {
            taken.push(format!("the crash is remembered: {remember}"));
            self.settle_crash(remember);
        }
        if let Some(on) = every_logon {
            taken.push(format!("set values at every logon: {on}"));
            self.set_every_start(on);
        }
        if let Some(on) = after_crash {
            taken.push(format!("carry Auto on after a crash: {on}"));
            self.set_continue_after_crash(on);
        }
        if taken.is_empty() {
            return Err("no setting was named".into());
        }
        Ok(json!({ "done": taken.join(", ") }))
    }

    fn agent_setup(&mut self, m: &Value) -> Answer {
        if Controls::of(&self.state).shows_progress {
            return Err("a run is going on; stop it first (stop)".into());
        }
        if self.setup_busy.is_some() {
            return Err("a setup step is still running".into());
        }
        let what = m["what"].as_str().unwrap_or("all");
        if !["prime95", "ycruncher", "all", "pawnio", "everything"].contains(&what) {
            return Err("what is prime95, ycruncher, all, pawnio or everything".into());
        }
        self.start_setup(what);
        Ok(json!({ "done": format!("installing {what}; status shows when it is done") }))
    }

    fn agent_forget(&mut self, _: &Value) -> Answer {
        self.agent_at_rest()?;
        self.forget_learned();
        Ok(json!({ "done": "what was learned about the cores is cleared" }))
    }
}

/// The end of a text that fits into one message of the pipe, from a whole line on.
fn clip(text: &str) -> &str {
    const MOST: usize = 24 * 1024;
    if text.len() <= MOST {
        return text;
    }
    let mut from = text.len() - MOST;
    while !text.is_char_boundary(from) {
        from += 1;
    }
    text[from..]
        .find('\n')
        .map_or("", |n| &text[from + n + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window without hardware that behaves like the real one, at rest, with a folder of its own.
    fn window(tag: &str) -> App {
        let mut app = App::for_preview(&egui::Context::default(), "ready", true, false);
        app.shot = None;
        app.store = Store {
            root: std::env::temp_dir().join(format!("pbo-agent-{tag}-{}", std::process::id())),
        };
        app
    }

    fn ask(app: &mut App, m: Value) -> Answer {
        app.agent_message(&m.to_string())
    }

    const CHANGING: [&str; 8] = [
        "start_auto",
        "start_test",
        "stop",
        "set_values",
        "restore",
        "settings",
        "setup",
        "forget",
    ];

    #[test]
    fn with_the_switch_off_an_agent_can_read_and_change_nothing() {
        let mut app = window("off");
        let status = ask(&mut app, json!({"type": "status"})).unwrap();
        assert_eq!(status["agent_switch"], "off");
        assert_eq!(status["cores"].as_array().unwrap().len(), 8);
        assert_eq!(status["cores"][0]["value"], -20);
        assert!(ask(&mut app, json!({"type": "plan"})).is_ok());
        assert!(ask(&mut app, json!({"type": "log"})).is_ok());
        let (plan, held) = (app.plan.clone(), app.held.clone());
        for kind in CHANGING {
            let m = json!({
                "type": kind, "values": {"0": -5}, "cores": [1], "list": "QuickCheck", "safety": 1
            });
            assert_eq!(ask(&mut app, m), Err(SWITCH_OFF.to_string()), "{kind}");
        }
        assert_eq!((app.plan, app.held, app.state), (plan, held, State::Ready));
    }

    #[test]
    fn no_message_turns_the_switch() {
        let mut app = window("switch");
        let reading = ["status", "plan", "log", "switch", "allow", "agent"];
        for kind in CHANGING.into_iter().chain(reading) {
            let m = json!({
                "type": kind, "agent_switch": "on", "agent_allowed": true, "allowed": true
            });
            let _ = ask(&mut app, m);
            assert!(!app.agent_allowed, "{kind}");
        }
        // And the file the window keeps its settings in does not know it.
        assert!(!app.window_state().contains("agent"));
    }

    #[test]
    fn a_wrong_choice_changes_nothing() {
        let mut app = window("choice");
        app.agent_allowed = true;
        let before = (app.plan.clone(), app.intensity, app.auto_step);
        for mut m in [
            json!({"cores": [1, 8]}),
            json!({"cores": []}),
            json!({"cores": [1], "intensity": "wild"}),
            json!({"cores": [1], "step": 7}),
            json!({"intensity": "normal", "safety": -1}),
            json!({"safety": 2, "start": -31}),
            json!({"plan": "cores = [3]\n", "safety": 99}),
        ] {
            m["type"] = json!("settings");
            assert!(ask(&mut app, m.clone()).is_err(), "{m}");
            let now = (app.plan.clone(), app.intensity, app.auto_step);
            assert_eq!(before, now, "{m}");
        }
        let good = json!({
            "type": "settings", "cores": [1, 4], "intensity": "normal", "step": 2, "safety": 4,
            "start": -15
        });
        ask(&mut app, good).unwrap();
        assert_eq!(app.plan.cores, vec![1, 4]);
        assert_eq!((app.plan.guardband, app.plan.start), (4, 15));
        assert_eq!((app.intensity, app.auto_step), (Intensity::Normal, Some(2)));
    }

    #[test]
    fn values_outside_the_range_are_refused_before_one_is_written() {
        let mut app = window("values");
        app.agent_allowed = true;
        let without_processor = ask(
            &mut app,
            json!({"type": "set_values", "values": {"0": -20}}),
        )
        .unwrap_err();
        for values in [
            json!({"0": -20, "1": -31}),
            json!({"0": 5}),
            json!({"8": -5}),
            json!({"0": "deep"}),
            json!({}),
        ] {
            let m = json!({"type": "set_values", "values": values});
            let e = ask(&mut app, m).unwrap_err();
            // There is no processor here, and a write would say so: these never got that far.
            assert_ne!(e, without_processor, "{values}");
        }
    }

    #[test]
    fn nothing_is_changed_under_a_run_and_the_run_can_be_read() {
        let mut app = window("run");
        app.agent_allowed = true;
        app.state = State::Running { phase: 2, core: 4 };
        app.run_phase = 2;
        for kind in CHANGING.into_iter().filter(|k| *k != "stop") {
            let m = json!({
                "type": kind, "values": {"0": -5}, "list": "QuickCheck", "safety": 1
            });
            assert!(ask(&mut app, m).unwrap_err().contains("going on"), "{kind}");
        }
        let status = ask(&mut app, json!({"type": "status"})).unwrap();
        assert_eq!(status["state"], "Running");
        assert_eq!(status["testing"]["core"], 4);
        assert_eq!(status["auto_step"], 2);
    }

    /// The whole way an agent's question takes: over the real pipe into a window that draws, and back.
    #[test]
    fn a_question_goes_over_the_pipe_to_the_window_and_the_switch_holds_there() {
        let mut app = window("pipe");
        let Some(service) = open(&egui::Context::default()) else {
            return; // A real window has the door open on this machine.
        };
        app.agent = Some(service);
        let (tx, rx) = mpsc::channel();
        let (turned, switch) = mpsc::channel();
        std::thread::spawn(move || {
            let ask = |m: Value| {
                // The server makes its pipe on a thread of its own.
                for _ in 0..200 {
                    if let Ok(a) = pipe::call(AGENT_PIPE, &m.to_string()) {
                        return serde_json::from_str::<Value>(&a).unwrap();
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                panic!("the door never opened");
            };
            let set = json!({"type": "settings", "safety": 5});
            tx.send(ask(json!({"type": "status"}))).unwrap();
            tx.send(ask(set.clone())).unwrap();
            switch.recv().unwrap();
            tx.send(ask(set)).unwrap();
        });
        let mut answers = Vec::new();
        let until = Instant::now() + Duration::from_secs(10);
        while answers.len() < 3 && Instant::now() < until {
            app.answer_agent();
            answers.extend(rx.try_iter());
            // The person turns the switch after the second answer.
            if answers.len() == 2 && !app.agent_allowed {
                app.agent_allowed = true;
                turned.send(()).unwrap();
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(answers.len(), 3, "{answers:?}");
        assert_eq!(answers[0]["cores"].as_array().unwrap().len(), 8);
        assert_eq!(
            (&answers[1]["ok"], &answers[1]["error"]),
            (&json!(false), &json!(SWITCH_OFF))
        );
        assert_eq!(answers[2]["ok"], json!(true));
        assert_eq!(app.plan.guardband, 5);
    }

    #[test]
    fn the_end_of_a_long_log_fits_into_a_message() {
        let text = "eine Zeile mit Umlaut ü\n".repeat(4000);
        let end = clip(&text);
        assert!(end.len() <= 24 * 1024 && end.starts_with("eine Zeile"));
        assert_eq!(clip("kurz"), "kurz");
    }
}
