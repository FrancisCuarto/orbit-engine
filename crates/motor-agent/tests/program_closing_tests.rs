//! Alone in its file: once Studio is closing no program can start, for the whole process.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use motor_agent::testing::FakeProgram;
use motor_agent::{sign_in_at, stop_all_programs, Program, ProgramState};

#[test]
fn closing_studio_ends_every_program_and_starts_no_more() {
    let fake = FakeProgram::new("closing")
        .script("version", "out 2.1.354")
        .script("status", r#"out {"loggedIn":true}"#)
        .script("login", "linger\nsleep 60000");
    let exe = fake.exe();
    let started = Instant::now();
    let signing =
        std::thread::spawn(move || sign_in_at(Program::ClaudeCode, &exe, &AtomicBool::new(false)));
    std::thread::sleep(Duration::from_millis(500));
    stop_all_programs();
    assert!(!fake.left_something_running());
    let state = signing.join().unwrap();
    assert!(matches!(state, ProgramState::Failed(_)), "{state:?}");
    assert!(started.elapsed() < Duration::from_secs(10));
}
