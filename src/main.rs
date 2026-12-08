//! Tiny TOTP authenticator: each file in a directory is an account.
//! File name = label, file content = base32 secret (or an otpauth:// URI).

use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, Mac};
use sha1::Sha1;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::{cursor, execute, queue, terminal};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{env, fs, process};

struct Account {
    name: String,
    secret: Vec<u8>,
    digits: u32,
    period: u64,
}

fn decode_base32(s: &str) -> Option<Vec<u8>> {
    let clean: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '=')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if clean.is_empty() {
        return None;
    }
    BASE32_NOPAD.decode(clean.as_bytes()).ok()
}

fn parse(name: String, content: &str) -> Option<Account> {
    let content = content.trim();
    let (mut digits, mut period) = (6, 30);
    let secret = if let Some(rest) = content.strip_prefix("otpauth://totp/") {
        let query = rest.split_once('?')?.1;
        let mut secret = None;
        for pair in query.split('&') {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            match k.to_ascii_lowercase().as_str() {
                "secret" => secret = decode_base32(v),
                "digits" => digits = v.parse().ok()?,
                "period" => period = v.parse().ok()?,
                _ => {}
            }
        }
        secret?
    } else {
        decode_base32(content)?
    };
    if !(6..=10).contains(&digits) || period == 0 {
        return None;
    }
    Some(Account { name, secret, digits, period })
}

fn totp(acc: &Account, unix: u64) -> String {
    let counter = unix / acc.period;
    let mut mac = Hmac::<Sha1>::new_from_slice(&acc.secret).expect("hmac accepts any key length");
    mac.update(&counter.to_be_bytes());
    let h = mac.finalize().into_bytes();
    let off = (h[19] & 0x0f) as usize;
    let bin = u32::from_be_bytes([h[off] & 0x7f, h[off + 1], h[off + 2], h[off + 3]]);
    format!("{:0width$}", bin as u64 % 10u64.pow(acc.digits), width = acc.digits as usize)
}

/// Group like authenticator apps: "123 456".
fn pretty(code: &str) -> String {
    let mid = code.len() / 2;
    format!("{} {}", &code[..mid], &code[mid..])
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

fn load(dir: &Path) -> Vec<Account> {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| {
        eprintln!("otot: cannot read {}: {e}", dir.display());
        process::exit(1);
    });
    let mut accounts: Vec<Account> = entries
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let content = fs::read_to_string(e.path()).ok()?;
            parse(name, &content) // silently skip files that aren't secrets
        })
        .collect();
    accounts.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    accounts
}

/// One display line per account. `selected` draws a cursor marker (interactive mode).
fn render_lines(accounts: &[&Account], selected: Option<usize>) -> Vec<String> {
    let now = now();
    let width = accounts.iter().map(|a| a.name.len()).max().unwrap_or(0);
    accounts
        .iter()
        .enumerate()
        .map(|(i, acc)| {
            let left = acc.period - now % acc.period;
            let bar_len = 10;
            let filled = (left * bar_len / acc.period) as usize;
            let color = if left <= 5 { "\x1b[31m" } else { "\x1b[32m" };
            let (mark, name) = match selected {
                Some(s) if s == i => ("\x1b[36m›\x1b[0m", format!("\x1b[1;36m{:<width$}\x1b[0m", acc.name)),
                Some(_) => (" ", format!("{:<width$}", acc.name)),
                None => (" ", format!("{:<width$}", acc.name)),
            };
            format!(
                "{mark} {name}  \x1b[1m{color}{}\x1b[0m  {color}{}{}\x1b[0m {:>2}s",
                pretty(&totp(acc, now)),
                "█".repeat(filled),
                "░".repeat(bar_len as usize - filled),
                left,
            )
        })
        .collect()
}

/// Copy text to the system clipboard: native tool first, then the OSC 52
/// terminal escape (works in most modern terminals, even over SSH).
fn copy_to_clipboard(text: &str) -> bool {
    let tools: &[(&str, &[&str])] = &[
        ("pbcopy", &[]),
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
        ("clip.exe", &[]),
    ];
    for (cmd, args) in tools {
        let child = Command::new(cmd)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Ok(mut child) = child {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            if child.wait().map(|s| s.success()).unwrap_or(false) {
                return true;
            }
        }
    }
    let b64 = data_encoding::BASE64.encode(text.as_bytes());
    let mut out = std::io::stdout();
    write!(out, "\x1b]52;c;{b64}\x07").and_then(|_| out.flush()).is_ok()
}

fn usage() -> ! {
    eprintln!(
        "usage: otot [-1|--once] [-c|--copy] [-q|--code] [-d DIR] [FILTER]\n\n\
         Shows TOTP codes for every secret file in DIR (default: $OTOT_DIR or current dir).\n\
         Each file name is the account label; its content is a base32 secret or otpauth:// URI.\n\n\
         \x20 -1, --once   print codes once and exit (no live view)\n\
         \x20 -c, --copy   copy the first matching code to the clipboard and exit\n\
         \x20 -q, --code   print only the code(s), one per line, and exit\n\
         \x20 -d DIR       directory containing secret files\n\
         \x20 FILTER       only show accounts whose name contains FILTER\n\n\
         Live view keys: ↑/↓ or j/k select · Enter, c or 1-9 copy · q quit"
    );
    process::exit(2);
}

/// Puts the terminal back to normal even if we panic or return early.
struct TermGuard;
impl Drop for TermGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let _ = execute!(std::io::stdout(), cursor::Show, terminal::LeaveAlternateScreen);
    }
}

fn interactive(accounts: &[&Account]) -> std::io::Result<()> {
    let mut out = std::io::stdout();
    terminal::enable_raw_mode()?;
    let _guard = TermGuard;
    execute!(out, terminal::EnterAlternateScreen, cursor::Hide)?;

    let mut sel = 0usize;
    let mut status: Option<(String, Instant)> = None;
    loop {
        // Draw
        queue!(out, cursor::MoveTo(0, 0), terminal::Clear(terminal::ClearType::All))?;
        write!(out, "\r\n")?;
        for line in render_lines(accounts, Some(sel)) {
            write!(out, " {line}\r\n")?;
        }
        write!(out, "\r\n")?;
        match &status {
            Some((msg, at)) if at.elapsed() < Duration::from_secs(2) => write!(out, "  {msg}\r\n")?,
            _ => write!(
                out,
                "  \x1b[2m↑/↓ select · enter copy · 1-9 quick copy · q quit\x1b[0m\r\n"
            )?,
        }
        out.flush()?;

        // Wait for a key, or until the next second tick to refresh the timers.
        let ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().subsec_millis() as u64;
        if !event::poll(Duration::from_millis(1000 - ms + 5))? {
            continue;
        }
        let Event::Key(KeyEvent { code, modifiers, kind, .. }) = event::read()? else { continue };
        if kind != KeyEventKind::Press {
            continue;
        }
        let ctrl = modifiers.contains(KeyModifiers::CONTROL);
        let copy_idx = match code {
            KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
            KeyCode::Char('c') if ctrl => return Ok(()),
            KeyCode::Up | KeyCode::Char('k') => {
                sel = (sel + accounts.len() - 1) % accounts.len();
                None
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => {
                sel = (sel + 1) % accounts.len();
                None
            }
            KeyCode::Enter | KeyCode::Char('c') | KeyCode::Char(' ') | KeyCode::Char('y') => Some(sel),
            KeyCode::Char(d @ '1'..='9') => {
                let i = d as usize - '1' as usize;
                (i < accounts.len()).then_some(i)
            }
            _ => None,
        };
        if let Some(i) = copy_idx {
            sel = i;
            let acc = accounts[i];
            let code = totp(acc, now());
            let msg = if copy_to_clipboard(&code) {
                format!("\x1b[32m✓ Copied {} code for {}\x1b[0m", pretty(&code), acc.name)
            } else {
                "\x1b[31m✗ Could not access the clipboard\x1b[0m".to_string()
            };
            status = Some((msg, Instant::now()));
        }
    }
}

fn main() {
    let mut once = false;
    let mut copy = false;
    let mut code_only = false;
    let mut dir: Option<PathBuf> = None;
    let mut filter: Option<String> = None;
    let mut args = env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-1" | "--once" => once = true,
            "-c" | "--copy" => copy = true,
            "-q" | "--code" => code_only = true,
            "-d" | "--dir" => dir = Some(args.next().unwrap_or_else(|| usage()).into()),
            "-h" | "--help" => usage(),
            _ if a.starts_with('-') => usage(),
            _ => filter = Some(a),
        }
    }
    let dir = dir
        .or_else(|| env::var_os("OTOT_DIR").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    let all = load(&dir);
    if all.is_empty() {
        eprintln!("otot: no secret files found in {}", dir.display());
        process::exit(1);
    }
    let accounts: Vec<&Account> = match &filter {
        Some(f) => {
            let f = f.to_lowercase();
            all.iter().filter(|a| a.name.to_lowercase().contains(&f)).collect()
        }
        None => all.iter().collect(),
    };
    if accounts.is_empty() {
        eprintln!("otot: no account matches {:?}", filter.unwrap_or_default());
        process::exit(1);
    }

    if copy {
        let acc = accounts[0];
        let code = totp(acc, now());
        if !copy_to_clipboard(&code) {
            eprintln!("otot: could not access the clipboard");
            process::exit(1);
        }
        eprintln!("Copied {} code for {}", pretty(&code), acc.name);
        return;
    }

    if code_only {
        let now = now();
        for acc in &accounts {
            println!("{}", totp(acc, now));
        }
        return;
    }

    if once || !std::io::stdout().is_terminal() {
        for line in render_lines(&accounts, None) {
            println!("{line}");
        }
        return;
    }

    if let Err(e) = interactive(&accounts) {
        eprintln!("otot: {e}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 6238 SHA1 test vectors (8 digits).
    #[test]
    fn rfc6238() {
        let acc = Account {
            name: "t".into(),
            secret: b"12345678901234567890".to_vec(),
            digits: 8,
            period: 30,
        };
        for (t, want) in [
            (59, "94287082"),
            (1111111109, "07081804"),
            (1111111111, "14050471"),
            (1234567890, "89005924"),
            (2000000000, "69279037"),
            (20000000000, "65353130"),
        ] {
            assert_eq!(totp(&acc, t), want);
        }
    }

    #[test]
    fn parses_uri_and_raw() {
        assert!(parse("a".into(), "JBSWY3DPEHPK3PXP\n").is_some());
        assert!(parse("a".into(), "jbsw y3dp ehpk 3pxp").is_some());
        let u = parse("a".into(), "otpauth://totp/X?secret=JBSWY3DPEHPK3PXP&digits=8").unwrap();
        assert_eq!(u.digits, 8);
        assert!(parse("a".into(), "[package]\nname = \"x\"").is_none());
    }
}
