//! The command line of the core (doc/scap_impl.md#the-command-line): for tests and for whoever
//! develops the app. It is a client of the core like the window, and is not delivered.
//!
//! ```text
//! scap screens                                         the screens of this machine
//! scap grab [--rect x,y,w,h | --screen ID | --window] [--pointer] --out FILE.png|.jpg|.bmp
//! scap record --out FILE.mp4|.gif [--rect x,y,w,h] [--seconds N] [--fps N] [--pointer]
//! scap video info FILE                                 a video's length, frames, key frames (borders), sound
//! scap video cut FILE --out FILE --from MS --to MS [--precise] [--no-sound]
//!                                                      a range of a video cut (lossless unless --precise)
//! scap name [--format F] [--zone Z] [--time T]         the name a capture taken now is saved under
//! scap call <api> [json] [--data DIR]                  one api called, its answer printed
//! scap serve [--port N] [--data DIR]                   the apis over http, for the pages in a browser (feature dev-server)
//! ```
//!
//! `SCAP_CAPTURE_STAND_IN=1` draws a stand-in for the screens (the only screens there are off Windows).

use scap::capture::{self, Rect};
use scap::name_format::{self, NameVars, Zone};
use scap::record::{RecordFormat, RecordOption, Recorder};
use scap::{api, image_ops};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

fn option<'a>(arg_list: &'a [String], name: &str) -> Option<&'a str> {
    arg_list.iter().position(|arg| arg == name).and_then(|position| arg_list.get(position + 1)).map(String::as_str)
}

fn flag(arg_list: &[String], name: &str) -> bool {
    arg_list.iter().any(|arg| arg == name)
}

fn fail(message: impl std::fmt::Display) -> i32 {
    eprintln!("{message}");
    2
}

fn rect_of(text: &str) -> Option<Rect> {
    let number_list: Vec<i64> = text.split(',').filter_map(|one| one.trim().parse().ok()).collect();
    (number_list.len() == 4 && number_list[2] > 0 && number_list[3] > 0).then(|| Rect::new(number_list[0] as i32, number_list[1] as i32, number_list[2] as u32, number_list[3] as u32))
}

fn rect_asked(arg_list: &[String]) -> Result<Rect, String> {
    if let Some(said) = option(arg_list, "--rect") {
        return rect_of(said).ok_or_else(|| "--rect is x,y,width,height".to_string());
    }
    if flag(arg_list, "--window") {
        return capture::window_front_rect().map_err(|error| error.message);
    }
    let screen_list = capture::screen_list().map_err(|error| error.message)?;
    let screen = match option(arg_list, "--screen") {
        Some(id) => screen_list.iter().find(|screen| screen.id == id).ok_or_else(|| format!("there is no screen {id}"))?,
        None => screen_list.iter().find(|screen| screen.is_primary).or(screen_list.first()).ok_or_else(|| "there is no screen".to_string())?,
    };
    Ok(screen.rect)
}

fn grab(arg_list: &[String]) -> i32 {
    let Some(out) = option(arg_list, "--out") else { return fail("--out is not said") };
    let rect = match rect_asked(arg_list) {
        Ok(rect) => rect,
        Err(message) => return fail(message),
    };
    let started = std::time::Instant::now();
    let frame = match capture::grab(&rect, flag(arg_list, "--pointer")) {
        Ok(frame) => frame,
        Err(error) => return fail(error),
    };
    let read_ms = started.elapsed().as_millis();
    let bytes = match out.rsplit('.').next().unwrap_or("").to_lowercase().as_str() {
        "jpg" | "jpeg" => image_ops::jpeg_encode(&frame, 90),
        "bmp" => Ok(image_ops::bmp_encode(&frame)),
        _ => image_ops::png_encode(&frame, true),
    };
    match bytes.and_then(|bytes| std::fs::write(out, &bytes).map(|_| bytes.len()).map_err(Into::into)) {
        Ok(size) => {
            println!("{}", json!({ "path": out, "rect": rect.view(), "size": size, "readMs": read_ms, "writeMs": started.elapsed().as_millis() - read_ms, "isReal": capture::is_real() }));
            0
        }
        Err(error) => fail(error),
    }
}

fn record(arg_list: &[String]) -> i32 {
    let Some(out) = option(arg_list, "--out") else { return fail("--out is not said") };
    let format = match RecordFormat::of(out.rsplit('.').next().unwrap_or("")) {
        Ok(format) => format,
        Err(error) => return fail(error),
    };
    let rect = match rect_asked(arg_list) {
        Ok(rect) => rect,
        Err(message) => return fail(message),
    };
    let seconds: f64 = option(arg_list, "--seconds").and_then(|said| said.parse().ok()).unwrap_or(3.0);
    let fps: u32 = option(arg_list, "--fps").and_then(|said| said.parse().ok()).unwrap_or(15);
    let key_frame_seconds: f64 = option(arg_list, "--key-frame-seconds").and_then(|said| said.parse().ok()).unwrap_or(1.0);
    let recorder = match Recorder::start(RecordOption { rect, fps, with_pointer: flag(arg_list, "--pointer"), format, path: PathBuf::from(out), bitrate_mbps: 0.0, key_frame_seconds }) {
        Ok(recorder) => recorder,
        Err(error) => return fail(error),
    };
    std::thread::sleep(Duration::from_millis((seconds * 1000.0) as u64));
    match recorder.stop() {
        Ok(done) => {
            println!("{done}");
            0
        }
        Err(error) => fail(error),
    }
}

fn video(arg_list: &[String]) -> i32 {
    let (Some(what), Some(file)) = (arg_list.first(), arg_list.get(1)) else { return fail("scap video info FILE | scap video cut FILE --out FILE --from MS --to MS [--precise] [--no-sound]") };
    let path = PathBuf::from(file);
    let done = match what.as_str() {
        "info" => scap::record::trim::video_info(&path),
        "cut" => {
            let Some(out) = option(arg_list, "--out") else { return fail("--out FILE is where the range is written") };
            let ms = |name: &str| option(arg_list, name).and_then(|said| said.parse::<u64>().ok());
            let (Some(from), Some(to)) = (ms("--from"), ms("--to")) else { return fail("--from MS --to MS: the range kept, in ms") };
            let option = scap::record::trim::CutOption { is_lossless: !flag(arg_list, "--precise"), is_sound_removed: flag(arg_list, "--no-sound"), key_frame_seconds: 1.0 };
            scap::record::trim::video_trim(&path, &PathBuf::from(out), from, to, option)
        }
        other => return fail(format!("scap video info | cut, not {other}")),
    };
    match done {
        Ok(done) => {
            println!("{done}");
            0
        }
        Err(error) => fail(error),
    }
}

fn name(arg_list: &[String]) -> i32 {
    let format = option(arg_list, "--format").unwrap_or(name_format::FORMAT_DEFAULT);
    let zone = match Zone::parse(option(arg_list, "--zone").unwrap_or("local")) {
        Ok(zone) => zone,
        Err(error) => return fail(error),
    };
    let time = match option(arg_list, "--time") {
        Some(said) => match name_format::time_parse(said) {
            Some(time) => time,
            None => return fail("--time is a time with its zone: 2026-12-12T02:25:22.004+09:00"),
        },
        None => chrono::Utc::now(),
    };
    match name_format::format_explain(format, &zone, time, &NameVars { number: 1, width: 1920, height: 1080, mode: "region".into() }) {
        Ok(explained) => {
            println!("{explained}");
            0
        }
        Err(error) => fail(error),
    }
}

fn data_dir(arg_list: &[String]) -> PathBuf {
    option(arg_list, "--data").map(PathBuf::from).or_else(|| std::env::var_os("SCAP_DATA_DIR").map(PathBuf::from)).unwrap_or_else(|| std::env::temp_dir().join("scap-data-dev"))
}

#[cfg(feature = "dev-server")]
fn serve(arg_list: &[String]) -> i32 {
    let port: u16 = option(arg_list, "--port").and_then(|said| said.parse().ok()).unwrap_or(45430);
    let server = match tiny_http::Server::http(("127.0.0.1", port)) {
        Ok(server) => std::sync::Arc::new(server),
        Err(error) => return fail(format!("the port {port} could not be listened on: {error}")),
    };
    let core = match api::Api::open(&data_dir(arg_list)) {
        Ok(core) => std::sync::Arc::new(core),
        Err(error) => return fail(error),
    };
    println!("scap serve: http://127.0.0.1:{port}/api (POST {{ name, param }}), /api-bytes?name=&param= (POST bytes), /file/… (GET)");
    let mut worker_list = Vec::new();
    for _ in 0..4 {
        let (server, core) = (std::sync::Arc::clone(&server), std::sync::Arc::clone(&core));
        worker_list.push(std::thread::spawn(move || {
            let header = |key: &str, value: &str| tiny_http::Header::from_bytes(key.as_bytes(), value.as_bytes()).unwrap();
            loop {
                let Ok(mut request) = server.recv() else { break };
                let url = request.url().to_string();
                let (path, query) = url.split_once('?').unwrap_or((url.as_str(), ""));
                let query_of = |key: &str| query.split('&').filter_map(|pair| pair.split_once('=')).find(|(name, _)| *name == key).map(|(_, value)| api::percent_decode(value));
                let mut body = Vec::new();
                let _ = request.as_reader().read_to_end(&mut body);
                let cors = [header("Access-Control-Allow-Origin", "*"), header("Access-Control-Allow-Headers", "content-type"), header("Cache-Control", "no-store")];
                // a part of a file asked for (a video sought in): bytes=from-to, as the window's scap: answers
                let range = request.headers().iter().find(|one| one.field.equiv("Range")).and_then(|one| one.value.as_str().strip_prefix("bytes=").and_then(|said| said.split_once('-')).map(|(from, to)| (from.parse::<u64>().unwrap_or(0), to.parse::<u64>().ok())));
                let mut extra = vec![header("Accept-Ranges", "bytes")];
                let (status, content_type, answer): (u16, String, Vec<u8>) = if request.method() == &tiny_http::Method::Options {
                    (204, "text/plain".into(), Vec::new())
                } else if path == "/api" {
                    let said: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                    (200, "application/json; charset=utf-8".into(), core.call(said["name"].as_str().unwrap_or(""), &said["param"]).to_string().into_bytes())
                } else if path == "/api-bytes" {
                    let param: Value = query_of("param").and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null);
                    (200, "application/json; charset=utf-8".into(), core.call_bytes(&query_of("name").unwrap_or_default(), &param, &body).to_string().into_bytes())
                } else if let Some(rest) = path.strip_prefix("/file/") {
                    match core.file_get(&api::percent_decode(rest)) {
                        Ok(api::FileGot::Bytes(content_type, bytes)) => (200, content_type, bytes.to_vec()),
                        Ok(api::FileGot::Path(content_type, file)) => match (std::fs::read(&file), range) {
                            (Ok(bytes), Some((from, to))) if (from as usize) < bytes.len() => {
                                let to = to.map_or(bytes.len() - 1, |to| (to as usize).min(bytes.len() - 1));
                                extra.push(header("Content-Range", &format!("bytes {from}-{to}/{}", bytes.len())));
                                (206, content_type, bytes[from as usize..=to].to_vec())
                            }
                            (Ok(bytes), _) => (200, content_type, bytes),
                            (Err(error), _) => (404, "text/plain; charset=utf-8".into(), error.to_string().into_bytes()),
                        },
                        Err(error) => (404, "text/plain; charset=utf-8".into(), error.message.into_bytes()),
                    }
                } else {
                    (404, "text/plain".into(), Vec::new())
                };
                let mut response = tiny_http::Response::from_data(answer).with_status_code(status).with_header(header("Content-Type", &content_type));
                for one in cors.into_iter().chain(extra) {
                    response = response.with_header(one);
                }
                let _ = request.respond(response);
            }
        }));
    }
    for worker in worker_list {
        let _ = worker.join();
    }
    0
}

#[cfg(not(feature = "dev-server"))]
fn serve(_arg_list: &[String]) -> i32 {
    fail("scap serve is of the feature dev-server: cargo run -p scap --features dev-server --bin scap -- serve")
}

fn main() {
    let arg_list: Vec<String> = std::env::args().skip(1).collect();
    let rest = arg_list.get(1..).unwrap_or(&[]);
    let code = match arg_list.first().map(String::as_str) {
        Some("screens") => match capture::screen_list() {
            Ok(screen_list) => {
                println!("{}", json!({ "isReal": capture::is_real(), "screenList": screen_list.iter().map(|screen| screen.view()).collect::<Vec<Value>>(), "pointer": capture::pointer_position() }));
                0
            }
            Err(error) => fail(error),
        },
        Some("grab") => grab(rest),
        Some("record") => record(rest),
        Some("video") => video(rest),
        Some("name") => name(rest),
        Some("call") => match rest.first() {
            Some(name) => {
                let param: Value = rest.get(1).filter(|text| !text.starts_with("--")).map(|text| serde_json::from_str(text).unwrap_or(Value::Null)).unwrap_or_else(|| json!({}));
                match api::Api::open(&data_dir(rest)) {
                    Ok(core) => {
                        let answer = core.call(name, &param);
                        println!("{answer}");
                        if answer["code"] == json!(0) { 0 } else { 2 }
                    }
                    Err(error) => fail(error),
                }
            }
            None => fail("scap call <api> [json] [--data DIR]"),
        },
        Some("serve") => serve(rest),
        _ => fail("scap <screens | grab | record | name | call | serve> …   (the head of core/src/bin/scap.rs says each)"),
    };
    std::process::exit(code);
}
