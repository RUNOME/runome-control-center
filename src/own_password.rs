//! Changes the password of the user, which needs the current one.

use std::{
    io::{self, Write},
    process::{Command, Stdio},
    sync::mpsc::{Receiver, Sender, channel},
    thread,
};

use rtk::window::Waker;

const PROGRAM: &str = "passwd";

pub struct OwnPassword {
    waker: Waker,
    sender: Sender<Result<(), String>>,
    results: Receiver<Result<(), String>>,
    is_changing: bool,
}

/// Returns what the program said last without its own name.
fn reason(output: &str) -> String {
    let last = output.lines().rev().map(str::trim).find(|line| !line.is_empty());
    let text = last.map_or("The program gave no reason", |line| {
        line.strip_prefix("passwd: ").unwrap_or(line)
    });
    format!("The password was not changed: {}.", text.trim_end_matches('.'))
}

/// Gives the answers to the program in the order in which it asks.
fn change(program: &str, current: &str, new: &str) -> Result<(), String> {
    let run = || -> io::Result<_> {
        let mut child = Command::new(program)
            .env("LC_ALL", "C")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut input) = child.stdin.take() {
            let written = input.write_all(format!("{current}\n{new}\n{new}\n").as_bytes());
            // A program that ends early tells its reason instead of reading on.
            if let Err(error) = written.or_else(|error| match error.kind() {
                io::ErrorKind::BrokenPipe => Ok(()),
                _ => Err(error),
            }) {
                child.kill()?;
                return Err(error);
            }
        }
        child.wait_with_output()
    };
    let output = run().map_err(|error| format!("The password cannot be changed: {error}."))?;
    if output.status.success() {
        return Ok(());
    }
    Err(reason(&String::from_utf8_lossy(&output.stderr)))
}

impl OwnPassword {
    pub fn new(waker: Waker) -> Self {
        let (sender, results) = channel();
        Self {
            waker,
            sender,
            results,
            is_changing: false,
        }
    }

    pub fn is_changing(&self) -> bool {
        self.is_changing
    }

    pub fn change(&mut self, current: &str, new: &str) {
        if self.is_changing {
            return;
        }
        self.is_changing = true;
        let (sender, waker) = (self.sender.clone(), self.waker.clone());
        let (current, new) = (current.to_owned(), new.to_owned());
        thread::spawn(move || {
            // The window may be closed before the program is done.
            sender.send(change(PROGRAM, &current, &new)).unwrap_or_default();
            waker.wake();
        });
    }

    /// Returns once why the password was not changed.
    pub fn take_problem(&mut self) -> Option<String> {
        let result = self.results.try_recv().ok()?;
        self.is_changing = false;
        result.err()
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, os::unix::fs::PermissionsExt};

    use super::*;

    #[test]
    fn answers_come_in_the_right_order() {
        let program = env::temp_dir().join(format!("runome-passwd-{}", std::process::id()));
        let script = "#!/bin/sh\nread -r a; read -r b; read -r c\n[ \"$a $b $c\" = \"old new new\" ] && exit 0\n\
                      echo 'passwd: Authentication token manipulation error' >&2; exit 1\n";
        fs::write(&program, script).expect("the program can be written");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).expect("the program can be allowed");
        let path = program.to_string_lossy();
        assert_eq!(change(&path, "old", "new"), Ok(()));
        let refused = change(&path, "wrong", "new").expect_err("the password is wrong");
        assert!(
            refused.ends_with("Authentication token manipulation error."),
            "{refused}"
        );
        fs::remove_file(&program).expect("the program can be removed");
    }
}
