//! Alone in its file: once Studio is closing no program can start, for the whole process.

use std::time::{Duration, Instant};

use motor_agent::testing::FakeProgram;
use motor_agent::{check_at, stop_all_programs, Program, ProgramState};

#[test]
fn closing_studio_ends_every_program_and_starts_no_more() {
    // Any use would do; this one runs until it is stopped.
    let fake = FakeProgram::new("closing").script("version", "linger\nsleep 60000");
    let exe = fake.exe();
    let started = Instant::now();
    let running = std::thread::spawn(move || check_at(Program::ClaudeCode, &exe));
    fake.wait_until_started();
    stop_all_programs();
    assert!(!fake.left_something_running());
    let state = running.join().unwrap();
    assert!(matches!(state, ProgramState::Failed(_)), "{state:?}");
    let state = check_at(Program::ClaudeCode, &fake.exe());
    assert!(
        matches!(&state, ProgramState::Failed(e) if e.details().contains("closing")),
        "{state:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(40));
}
