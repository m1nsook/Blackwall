#![forbid(unsafe_code)]

use std::{
    env,
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
    path::Path,
    process::ExitCode,
};

use blackwall::{Category, Error, MAX_SOURCE_BYTES, compile};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    ExitCode::from(command(&args))
}

fn command(args: &[OsString]) -> u8 {
    let [action, filename] = args else {
        return usage();
    };
    let run = match action.to_str() {
        Some("run") => true,
        Some("check") => false,
        _ => return usage(),
    };
    let path = Path::new(filename);
    let mut bytes = Vec::new();
    let input = File::open(path).and_then(|file| {
        file.take((MAX_SOURCE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
    });
    if let Err(error) = input {
        report(format_args!("{}: Input: {error}", path.display()));
        return Category::Input.exit_code();
    }
    match compile(&bytes) {
        Ok(program) if run => {
            let mut output = io::stdout().lock();
            if let Err(error) = program.run(&mut output) {
                return diagnostic(path, &bytes, &error);
            }
            if let Err(error) = output.flush() {
                report(format_args!(
                    "{}: Host: output failed: {error}",
                    path.display()
                ));
                return Category::Host.exit_code();
            }
            0
        }
        Ok(_) => 0,
        Err(error) => diagnostic(path, &bytes, &error),
    }
}

fn diagnostic(path: &Path, bytes: &[u8], error: &Error) -> u8 {
    let source = std::str::from_utf8(bytes).unwrap_or_else(|utf8| {
        std::str::from_utf8(&bytes[..utf8.valid_up_to()]).expect("valid UTF-8 prefix")
    });
    let position = |span: blackwall::Span| {
        let (line, column) = span.line_column(source);
        format!("{}:{line}:{column}", path.display())
    };
    report(format_args!("{}: {error}", position(error.span)));
    if let Some(span) = error.related {
        report(format_args!("  previous declaration at {}", position(span)));
    }
    for frame in &error.frames {
        report(format_args!(
            "  in {} at {}",
            frame.function,
            position(frame.span)
        ));
    }
    error.category.exit_code()
}

fn usage() -> u8 {
    report(format_args!("usage: bwc <check|run> FILE"));
    Category::Input.exit_code()
}

fn report(message: std::fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr().lock(), "{message}");
}
