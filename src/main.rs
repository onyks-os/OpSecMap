// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! Command line entry point for OpSecMap.
//!
//! This binary handles arguments, reads commands from standard input and prints
//! their results. Parsing, execution and rendering live in the `cli` module; the
//! model and evaluator live in the library crate.

mod cli;

use std::io::{self, BufRead, IsTerminal, Write};
use std::process::{self, ExitCode};
use std::{env, fs};

use cli::command::{self, Command};
use cli::session::Session;
use opsecmap::VERSION;
use zeroizing_alloc::ZeroAlloc;

/// Every block of memory is cleared when it is freed: the copies left behind
/// when a password or a decrypted map grows, or passes through the JSON
/// parser, do not stay in freed memory. `Zeroizing` still clears the
/// long-lived buffers as soon as they are dropped.
#[global_allocator]
static ALLOCATOR: ZeroAlloc<std::alloc::System> = ZeroAlloc(std::alloc::System);

/// A crash must not write the process's memory, with its passwords and maps,
/// to a core dump. This also stops other processes of the same user from
/// reading its memory through `ptrace` without root.
fn forbid_core_dumps() {
    #[cfg(target_os = "linux")]
    if let Err(error) =
        rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
    {
        eprintln!("opsecmap: could not turn off core dumps: {error}");
    }
}

/// Commands that build the fictional demo map.
const DEMO_MAP: &[&str] = &[
    "resource email Test email",
    "resource password-store Test password manager",
    "resource phone Test phone",
    "resource recovery-sheet Test recovery sheet",
    // Two routes toward the same target: AND inside each, OR across them.
    "route email-login email password-store,phone Email login",
    "route email-recovery email recovery-sheet Email recovery",
    // Both known procedures for email are documented.
    "coverage email complete",
];

/// Demo scenarios: title and the `evaluate` command that runs them.
const DEMO_SCENARIOS: &[(&str, &str)] = &[
    ("Phone lost", "evaluate recovery-sheet phone"),
    ("Only password manager", "evaluate password-store -"),
];

const USAGE: &str = "\
Usage: opsecmap [--demo | --help | --version]

Without arguments, opsecmap reads commands from standard input, one per line.
Type \"help\" for the list of commands, or run: opsecmap < commands.txt

  --demo         export and reopen a fictional example map, then evaluate two
                 scenarios on it
  -h, --help     print this message
  -V, --version  print the version";

/// Parses and executes one line, returning the lines to print.
///
/// Returns `Ok(None)` for `quit`, so the caller can stop reading.
fn run_line(session: &mut Session, line: &str) -> Result<Option<Vec<String>>, String> {
    match command::parse(line) {
        Ok(None) => Ok(Some(Vec::new())),
        Ok(Some(Command::Quit)) => Ok(None),
        Ok(Some(command)) => session
            .execute(command)
            .map(Some)
            .map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    }
}

/// Builds the demo map, exports it to a temporary file, opens that file in a new
/// session and evaluates each demo scenario on the reopened map.
///
/// The demo uses `export`, which writes plain text, so it never asks for a
/// password; the map is fictional. The temporary file is removed before the
/// scenarios run, whether or not the export and open succeeded.
fn run_demo(out: &mut impl Write) -> io::Result<ExitCode> {
    writeln!(out, "OpSecMap v{VERSION} — fictional example map")?;

    let mut built = Session::default();
    for line in DEMO_MAP {
        if let Err(e) = run_line(&mut built, line) {
            eprintln!("error in demo map (\"{line}\"): {e}");
            return Ok(ExitCode::FAILURE);
        }
    }

    // The process ID keeps two demos running at once from sharing a file.
    let path = env::temp_dir().join(format!("opsecmap-demo-{}.json", process::id()));
    let mut session = Session::default();
    let round_trip = built
        .execute(Command::Export { path: path.clone() })
        .and_then(|exported| {
            let opened = session.execute(Command::Open { path: path.clone() })?;
            Ok([exported, opened].concat())
        });
    // The file may not exist if exporting failed; there is nothing else to clean up.
    let _ = fs::remove_file(&path);
    match round_trip {
        Ok(lines) => {
            for line in lines {
                writeln!(out, "{line}")?;
            }
        }
        Err(e) => {
            eprintln!("error exporting or reopening the demo map: {e}");
            return Ok(ExitCode::FAILURE);
        }
    }

    for (title, line) in DEMO_SCENARIOS {
        writeln!(out)?;
        writeln!(out, "Scenario: {title}")?;
        match run_line(&mut session, line) {
            Ok(output) => {
                for output_line in output.unwrap_or_default() {
                    writeln!(out, "{output_line}")?;
                }
            }
            Err(e) => {
                eprintln!("error in demo scenario \"{title}\": {e}");
                return Ok(ExitCode::FAILURE);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Reads commands from standard input until `quit` or the end of input.
///
/// A failed command is reported on stderr with its line number and the next
/// line is read. The exit code is a failure if any command failed.
fn run_session(out: &mut impl Write) -> io::Result<ExitCode> {
    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    if interactive {
        writeln!(
            out,
            "OpSecMap v{VERSION}. Type \"help\" for the list of commands, \"quit\" to exit."
        )?;
    }

    let mut session = Session::default();
    let mut input = stdin.lock();
    let mut line = String::new();
    let mut line_number = 0_usize;
    let mut failures = 0_usize;
    loop {
        if interactive {
            write!(out, "> ")?;
            out.flush()?;
        }
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                eprintln!("error: cannot read input: {e}");
                return Ok(ExitCode::FAILURE);
            }
        }
        line_number += 1;

        match run_line(&mut session, &line) {
            Ok(Some(output)) => {
                for output_line in output {
                    writeln!(out, "{output_line}")?;
                }
            }
            Ok(None) => break,
            Err(e) => {
                eprintln!("error (line {line_number}): {e}");
                failures += 1;
            }
        }
    }

    Ok(if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Runs what the arguments ask for, printing to `out`.
///
/// # Errors
///
/// The error of the first write to `out` that fails; nothing runs after it.
fn run(args: &[&str], out: &mut impl Write) -> io::Result<ExitCode> {
    let code = match args {
        [] => run_session(out)?,
        ["--demo"] => run_demo(out)?,
        ["--version" | "-V"] => {
            writeln!(out, "opsecmap {VERSION}")?;
            ExitCode::SUCCESS
        }
        ["--help" | "-h"] => {
            writeln!(out, "{USAGE}")?;
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    };
    out.flush()?;
    Ok(code)
}

fn main() -> ExitCode {
    forbid_core_dumps();
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    // `println!` would panic when the reader closes the pipe, as `head` does.
    match run(&args, &mut io::stdout()) {
        Ok(code) => code,
        // Not a success: commands after the closed pipe did not run.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: cannot write output: {e}");
            ExitCode::FAILURE
        }
    }
}
