//! `pbo mcp`: PboStudio for an agent, over the Model Context Protocol (ADR-0017).
//!
//! The agent's program starts this command and talks to it in lines of JSON-RPC on standard input and output. It has no rights
//! and decides nothing: it translates each tool into a message for the PboStudio window, which runs with rights, and hands the
//! answer back. Whether something may be changed is the window's to say, by the switch a person turns there. What lies in files
//! beside the program or in the Windows log can be read without a window, too.
//!
//! Standard output belongs to the protocol: nothing else may be printed here.

use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::gui::AGENT_PIPE;
use crate::store::Store;

/// The versions of the protocol this speaks; what it uses is the same in all of them.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const NO_WINDOW: &str = "PboStudio is not open, or not with administrator rights. Ask the person to start pbo.exe and to confirm the question Windows asks; no program can do that for them.";

const INSTRUCTIONS: &str = "PboStudio tests the cores of an AMD Ryzen processor and finds each core's Curve Optimizer value (negative counts: deeper means less voltage). Reading always works; changing and starting need the switch AGENT in the window, which only the person can turn on. A value that is too deep can crash the computer at once, and during Auto a crash is an expected way to find the limit: before starting a run or setting a deeper value, make sure the person knows and has saved their work. Values are live and gone after a restart, unless they are entered in the BIOS or set at every logon. Auto checks what the cores hold, searches each core, and proves the result; it takes hours and goes on by itself. Follow it with pbo_wait and pbo_status. A core is only proven when Auto says it is done.";

/// How the window is asked: the pipe, or a stand-in in the tests.
type Ask<'a> = dyn Fn(&str) -> Result<String, String> + 'a;

fn tool(
    name: &str,
    changes: bool,
    description: &str,
    properties: Value,
    required: &[&str],
) -> Value {
    json!({
        "name": name,
        "description": if changes {
            format!("{description} Needs the switch AGENT in the window to be on.")
        } else {
            description.to_string()
        },
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
        "annotations": {
            "readOnlyHint": !changes,
            "destructiveHint": changes,
            "openWorldHint": false,
        },
    })
}

/// What Auto is told; the same names start it and set it.
fn choices() -> Value {
    json!({
        "cores": {"type": "array", "items": {"type": "integer"}, "description": "Core numbers from 0; left out: the ones chosen in the window"},
        "intensity": {"type": "string", "enum": ["fast", "normal", "thorough"], "description": "How long each test is"},
        "step": {"type": "integer", "minimum": 1, "maximum": 6, "description": "Counts the value moves with each test of the search"},
        "safety": {"type": "integer", "minimum": 0, "maximum": 10, "description": "Counts kept between the deepest value that held and the one that is set"},
        "start": {"type": "integer", "minimum": -30, "maximum": -1, "description": "Where the search of a core begins that holds no undervolt yet"},
        "at_the_end": {"type": "string", "enum": ["nothing", "keep_proving", "shut_down"], "description": "When Auto has proven the values: nothing; go on proving with other loads until it is stopped; or switch the computer off"}
    })
}

fn tools() -> Vec<Value> {
    let mut settings = choices();
    for (key, schema) in [
        (
            "plan",
            json!({"type": "string", "description": "The text of a plan file (see pbo_plan): the settings of the Advanced page"}),
        ),
        ("language", json!({"type": "string", "enum": ["de", "en"]})),
        ("dark", json!({"type": "boolean"})),
        (
            "set_values_at_every_logon",
            json!({"type": "boolean", "description": "On: keeps the values the cores hold now and makes the logon task that sets them. Off: removes the task"}),
        ),
        (
            "carry_auto_on_after_a_crash",
            json!({"type": "boolean", "description": "After a crash and the logon Auto goes on by itself"}),
        ),
        (
            "restore_point",
            json!({"type": "boolean", "description": "A restore point of Windows, at most once a day, before values are changed"}),
        ),
        (
            "remember_the_crash",
            json!({"type": "boolean", "description": "Decides about crash_in_daily_use from the status: true remembers the values of its cores as failed, false drops it. Ask the person"}),
        ),
    ] {
        settings[key] = schema;
    }
    vec![
        tool("pbo_status", false, "Everything at a glance: the value of every core, what each was seen to hold and to fail at, temperature and power, what is being tested, how far Auto is, the settings, and whether the switch is on.", json!({}), &[]),
        tool("pbo_wait", false, "Waits until the test moves on to another value or core, or the run ends, and then gives the status. Use it to follow a run instead of asking again and again.", json!({"seconds": {"type": "integer", "minimum": 1, "maximum": 50, "description": "The longest to wait (50)"}}), &[]),
        tool("pbo_log", false, "The end of today's log, without the readings.", json!({"lines": {"type": "integer", "minimum": 1, "maximum": 400}}), &[]),
        tool("pbo_machine_checks", false, "The hardware errors Windows has logged (WHEA) and the unexpected shutdowns, by crash and by core. Read-only and possible without the window.", json!({"days": {"type": "integer", "minimum": 1, "maximum": 3650}}), &[]),
        tool("pbo_test_lists", false, "The ready-made test lists, with what each is for and how long it takes for one core.", json!({}), &[]),
        tool("pbo_plan", false, "The plan of the Advanced page as text. Change it and hand it to pbo_start_test for a test of one's own.", json!({}), &[]),
        tool("pbo_start_auto", true, "Starts Auto: check, search, prove. It writes values to the processor and can crash the computer.", choices(), &[]),
        tool("pbo_start_test", true, "Starts a test: a ready-made list, or a plan of one's own. A list tests at the values the cores hold and changes none.", json!({
            "list": {"type": "string", "description": "The id of a list from pbo_test_lists"},
            "plan": {"type": "string", "description": "The text of a plan (see pbo_plan); with a search in it, it changes values"},
            "cores": {"type": "array", "items": {"type": "integer"}}
        }), &[]),
        tool("pbo_stop", true, "Stops the run that is going on; the values are put back.", json!({}), &[]),
        tool("pbo_set_values", true, "Sets the value of one or more cores and reads each back. Live until the next restart.", json!({
            "values": {"type": "object", "additionalProperties": {"type": "integer"}, "description": "Core number to value, for example {\"0\": -20, \"3\": -25}"}
        }), &["values"]),
        tool("pbo_restore_proven", true, "Puts every core back to what it was proven to hold, with the safety. Meant for after a crash.", json!({}), &[]),
        tool("pbo_settings", true, "Changes settings of the window. Only what is named changes.", settings, &[]),
        tool("pbo_setup", true, "Installs a test program from its vendor (checksum checked), or starts the installer of the driver.", json!({
            "what": {"type": "string", "enum": ["prime95", "ycruncher", "all", "pawnio", "everything"], "description": "all: both test programs. everything: the driver as well, whose installer the person has to click through"}
        }), &["what"]),
        tool("pbo_forget", true, "Clears what was learned about the cores. Auto then measures from the beginning. It cannot be undone.", json!({}), &[]),
    ]
}

/// Asks the window: the fields of its answer, or why there is none.
fn window(ask: &Ask, kind: &str, arguments: &Value) -> Result<Value, String> {
    let mut message = arguments.clone();
    if !message.is_object() {
        message = json!({});
    }
    message["type"] = json!(kind);
    let answer = ask(&message.to_string()).map_err(|_| NO_WINDOW.to_string())?;
    let mut v: Value =
        serde_json::from_str(&answer).map_err(|_| "the window's answer could not be read")?;
    if v["ok"] == json!(true) {
        if let Some(fields) = v.as_object_mut() {
            fields.remove("ok");
        }
        Ok(v)
    } else {
        Err(v["error"].as_str().unwrap_or("the window refused").into())
    }
}

/// What can be said without a window: what is in the files beside the program.
fn status_from_files() -> Value {
    let store = Store::beside_program();
    let (knowledge, bios) = store.load_knowledge();
    let learned: Vec<Value> = knowledge
        .iter()
        .map(|(c, k)| json!({"core": c, "deepest_that_held": k.best_passed, "failed_at": k.worst_failed}))
        .collect();
    json!({
        "window": "not reachable",
        "why": NO_WINDOW,
        "learned_about_the_cores": learned,
        "learned_under_bios": bios,
        "last_run_was_cut_off": store.read_run_state().is_some(),
    })
}

/// What has to change for a wait to be over: the state, the step, the core and the value.
fn place(status: &Value) -> Value {
    json!([
        status["state"],
        status["auto_step"],
        status["testing"]["core"],
        status["testing"]["value"],
    ])
}

fn wait(ask: &Ask, longest: Duration, every: Duration) -> Result<Value, String> {
    let until = Instant::now() + longest;
    let first = window(ask, "status", &json!({}))?;
    let began = place(&first);
    let mut last = first;
    while Instant::now() < until && last["state"] != "Ready" {
        std::thread::sleep(every);
        last = window(ask, "status", &json!({}))?;
        if place(&last) != began {
            break;
        }
    }
    Ok(last)
}

fn call(ask: &Ask, name: &str, arguments: &Value) -> Result<String, String> {
    let pretty = |v: Value| serde_json::to_string_pretty(&v).unwrap_or_default();
    let done = |v: Value| v["done"].as_str().unwrap_or("done").to_string();
    match name {
        "pbo_status" => Ok(pretty(
            window(ask, "status", &json!({})).or_else(|e| {
                if e == NO_WINDOW {
                    Ok(status_from_files())
                } else {
                    Err(e)
                }
            })?,
        )),
        "pbo_wait" => {
            let seconds = arguments["seconds"].as_u64().unwrap_or(50).clamp(1, 50);
            wait(ask, Duration::from_secs(seconds), Duration::from_secs(2)).map(pretty)
        }
        "pbo_log" => window(ask, "log", arguments)
            .map(|v| v["log"].as_str().unwrap_or("").to_string())
            .or_else(|e| {
                if e != NO_WINDOW {
                    return Err(e);
                }
                let lines = arguments["lines"].as_u64().unwrap_or(100).clamp(1, 400);
                let logs = Store::beside_program().logs_dir();
                Ok(crate::report::log_tail(&logs, lines as usize))
            })
            .map(|t| {
                if t.trim().is_empty() {
                    "nothing has been logged yet".to_string()
                } else {
                    t
                }
            }),
        "pbo_machine_checks" => {
            let days = arguments["days"].as_i64().unwrap_or(90).clamp(1, 3650);
            Ok(crate::history::lines(days).join("\n"))
        }
        "pbo_test_lists" => Ok(pretty(Value::Array(
            pbo_core::profiles::all()
                .iter()
                .map(|p| {
                    let (title, hint) =
                        pbo_app::text::profile_text(pbo_app::text::Lang::En, p.id);
                    json!({
                        "id": p.id,
                        "title": title,
                        "about": hint,
                        "minutes_for_one_core": p.minutes_per_core * p.iterations * p.legs.len() as u32,
                    })
                })
                .collect(),
        ))),
        "pbo_plan" => {
            window(ask, "plan", &json!({})).map(|v| v["plan"].as_str().unwrap_or("").to_string())
        }
        "pbo_start_auto" => window(ask, "start_auto", arguments).map(done),
        "pbo_start_test" => window(ask, "start_test", arguments).map(done),
        "pbo_stop" => window(ask, "stop", arguments).map(done),
        "pbo_set_values" => window(ask, "set_values", arguments).map(done),
        "pbo_restore_proven" => window(ask, "restore", arguments).map(done),
        "pbo_settings" => window(ask, "settings", arguments).map(done),
        "pbo_setup" => window(ask, "setup", arguments).map(done),
        "pbo_forget" => window(ask, "forget", arguments).map(done),
        other => Err(format!("there is no tool '{other}'")),
    }
}

/// One line from the agent: its answer, or none for a notification.
fn answer(ask: &Ask, line: &str) -> Option<Value> {
    let error = |id: Value, code: i64, text: &str| {
        Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": text}}))
    };
    // Windows PowerShell 5.1 puts a byte order mark before what it pipes into a program whose output is redirected.
    let line = line.trim_start_matches('\u{feff}');
    let Ok(request) = serde_json::from_str::<Value>(line) else {
        return error(Value::Null, -32700, "this is not JSON");
    };
    let Some(method) = request["method"].as_str() else {
        // An answer to something this never asks for, or no request at all.
        return if request.get("result").is_some() || request.get("error").is_some() {
            None
        } else {
            error(Value::Null, -32600, "a request needs a method")
        };
    };
    // Without an id it is a notification, and those are not answered.
    let id = request.get("id").cloned()?;
    let params = &request["params"];
    let result = match method {
        "initialize" => {
            let wanted = params["protocolVersion"].as_str().unwrap_or("");
            json!({
                "protocolVersion": VERSIONS.iter().find(|v| **v == wanted).unwrap_or(&VERSIONS[0]),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "pbostudio", "title": "PboStudio", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return error(id, -32602, "a call needs the name of a tool");
            };
            // What goes wrong in a tool is for the agent to read, so it is a result and not an error of the protocol.
            let (text, failed) = match call(ask, name, &params["arguments"]) {
                Ok(text) => (text, false),
                Err(text) => (text, true),
            };
            json!({"content": [{"type": "text", "text": text}], "isError": failed})
        }
        _ => return error(id, -32601, "this method is not known here"),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Serves until the agent's program closes the input.
pub fn run() -> i32 {
    let ask = |message: &str| pbo_os::pipe::call(AGENT_PIPE, message);
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(a) = answer(&ask, &line) {
            if writeln!(out, "{a}").and_then(|()| out.flush()).is_err() {
                break;
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    fn nobody(_: &str) -> Result<String, String> {
        Err("no helper answers".into())
    }

    #[test]
    fn a_byte_order_mark_before_the_request_is_not_held_against_it() {
        let line = "\u{feff}{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}";
        let a = answer(&nobody, line).expect("a request is answered");
        assert!(a["error"].is_null(), "{a}");
        assert!(a["result"]["tools"]
            .as_array()
            .is_some_and(|t| !t.is_empty()));
    }

    fn rpc(ask: &Ask, method: &str, params: Value) -> Value {
        let line = json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
        let a = answer(ask, &line.to_string()).expect("a request is answered");
        assert_eq!((&a["jsonrpc"], &a["id"]), (&json!("2.0"), &json!(7)));
        a
    }

    fn use_tool(ask: &Ask, name: &str, arguments: Value) -> (String, bool) {
        let a = rpc(
            ask,
            "tools/call",
            json!({"name": name, "arguments": arguments}),
        );
        (
            a["result"]["content"][0]["text"].as_str().unwrap().into(),
            a["result"]["isError"].as_bool().unwrap(),
        )
    }

    #[test]
    fn the_beginning_of_a_conversation() {
        let a = rpc(
            &nobody,
            "initialize",
            json!({"protocolVersion": "2025-03-26"}),
        );
        assert_eq!(a["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(a["result"]["serverInfo"]["name"], "pbostudio");
        assert!(a["result"]["capabilities"]["tools"].is_object());
        // A version nobody knows gets the newest one this speaks.
        let a = rpc(
            &nobody,
            "initialize",
            json!({"protocolVersion": "1999-01-01"}),
        );
        assert_eq!(a["result"]["protocolVersion"], VERSIONS[0]);
        let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert_eq!(answer(&nobody, &note.to_string()), None);
        assert_eq!(rpc(&nobody, "ping", json!({}))["result"], json!({}));
    }

    #[test]
    fn what_is_not_a_request_gets_the_code_for_it() {
        let code = |line: &str| answer(&nobody, line).unwrap()["error"]["code"].clone();
        assert_eq!(code("{ not json"), -32700);
        assert_eq!(code("[1, 2]"), -32600);
        assert_eq!(code(r#"{"jsonrpc":"2.0","id":1,"method":"nope"}"#), -32601);
        assert_eq!(
            code(r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}}"#),
            -32602
        );
    }

    #[test]
    fn every_tool_is_described_and_reaches_the_window_under_its_own_message() {
        let a = rpc(&nobody, "tools/list", json!({}));
        let list = a["result"]["tools"].as_array().unwrap().clone();
        assert_eq!(list.len(), 14);
        let seen = RefCell::new(Vec::new());
        let asked = |m: &str| {
            let v: Value = serde_json::from_str(m).unwrap();
            seen.borrow_mut()
                .push(v["type"].as_str().unwrap().to_string());
            Ok(json!({"ok": true, "done": "yes", "state": "Ready"}).to_string())
        };
        for t in &list {
            let name = t["name"].as_str().unwrap();
            assert_eq!(t["inputSchema"]["type"], "object", "{name}");
            let changes = t["annotations"]["readOnlyHint"] == json!(false);
            let says = t["description"].as_str().unwrap().contains("AGENT");
            assert_eq!(
                changes, says,
                "{name} has to say whether it needs the switch"
            );
            if changes {
                seen.borrow_mut().clear();
                assert_eq!(
                    use_tool(&asked, name, json!({})),
                    ("yes".into(), false),
                    "{name}"
                );
                assert_eq!(seen.borrow().len(), 1, "{name}");
            }
        }
    }

    #[test]
    fn a_refusal_and_a_missing_window_are_said_in_words() {
        let (text, failed) = use_tool(&nobody, "pbo_start_auto", json!({}));
        assert!(failed && text.contains("not open"), "{text}");
        let off = |_: &str| Ok(json!({"ok": false, "error": crate::gui::SWITCH_OFF}).to_string());
        let (text, failed) = use_tool(&off, "pbo_set_values", json!({"values": {"0": -5}}));
        assert!(failed && text.contains("the switch AGENT"), "{text}");
        // The status is there without a window, and says that there is none.
        let (text, failed) = use_tool(&nobody, "pbo_status", json!({}));
        assert!(!failed && text.contains("not reachable"), "{text}");
        let (_, failed) = use_tool(&nobody, "pbo_fly", json!({}));
        assert!(failed);
    }

    #[test]
    fn a_wait_ends_when_the_test_moves_on_or_nothing_runs() {
        let n = Cell::new(0);
        let moving = |_: &str| {
            n.set(n.get() + 1);
            let value = if n.get() < 4 { -20 } else { -25 };
            Ok(
                json!({"ok": true, "state": "Running", "testing": {"core": 2, "value": value}})
                    .to_string(),
            )
        };
        let last = wait(&moving, Duration::from_secs(5), Duration::from_millis(1)).unwrap();
        assert_eq!((n.get(), &last["testing"]["value"]), (4, &json!(-25)));
        let idle = |_: &str| Ok(json!({"ok": true, "state": "Ready"}).to_string());
        let began = Instant::now();
        wait(&idle, Duration::from_secs(30), Duration::from_secs(5)).unwrap();
        assert!(began.elapsed() < Duration::from_secs(1));
    }
}
