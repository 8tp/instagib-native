//! `aim-release`: the one tool that signs. It runs on the owner's computer and nowhere else.

#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!("aim-release runs on macOS and Linux");
    std::process::ExitCode::FAILURE
}

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    tool::main()
}

#[cfg(unix)]
mod tool {
    use std::fs;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Command, ExitCode};
    use std::time::Duration;

    use aim_release::desk::{Desk, Plan, To};
    use aim_release::keys::Key;
    use aim_release::outside::Upload;
    use aim_release::parcel::{self, Parcel};
    use aim_release::publish::{self, Found, Publisher};
    use aim_release::record::{self, Record, Signed};
    use aim_release::{Failure, builds, commit, installer, keys, seal, tried};
    use aim_update::live::Live;
    use aim_update::trust::{PublicKey, Trust};

    const HELP: &str = "\
aim-release status                   what is out
aim-release check                    whether that is what was published here last:
                                     0 yes, 1 no, 2 the server does not answer

aim-release sign release PACKAGES    the commit we stand on, with its packages in that folder,
            [--share N]              for N of a hundred players at first (10)
            [--needed]               older versions do not fit the server any more: everybody
                                     who has one gets it at once, and is told why
aim-release sign share N             for N of a hundred players from now on
aim-release sign pause | resume      nobody gets it any more | it goes on
aim-release publish                  has the owner's own program upload what was signed;
                                     asks once, and for no key

  --dry-run                          only say what would change
  --mend                             the server shows something else, and we know why
  --spare ID                         for the key with this id, which is not here: writes a file
                                     to be sealed where it is. Without an id it names them all

aim-release seal IN OUT --key PEM    signs such a file, on the computer the spare is on

aim-release key make [FILE]          a new release key, in this Mac's chip for good
aim-release key public [FILE]        its public half
aim-release keygen PEM               a new spare, in the open: make it where it stays
";
    const FIRST_SHARE: u8 = 10;
    const NAP: Duration = Duration::from_secs(3);

    struct Options {
        words: Vec<String>,
        share: u8,
        needed: bool,
        dry: bool,
        mend: bool,
        /// The id of the key that will sign, when it is not the one of this Mac.
        spare: Option<String>,
        key: Option<PathBuf>,
    }

    pub fn main() -> ExitCode {
        match options(std::env::args().skip(1)).and_then(|options| run(&options)) {
            Ok(code) => code,
            Err(why) => {
                eprintln!("{}", why.trim_end());
                ExitCode::FAILURE
            }
        }
    }

    fn options(mut args: impl Iterator<Item = String>) -> Result<Options, Failure> {
        let words = Vec::new();
        let (share, needed, dry, mend) = (FIRST_SHARE, false, false, false);
        let mut all = Options { words, share, needed, dry, mend, spare: None, key: None };
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--dry-run" => all.dry = true,
                "--mend" => all.mend = true,
                "--needed" => all.needed = true,
                "--spare" => all.spare = Some(args.next().unwrap_or_default()),
                "--share" => all.share = percent(&args.next().ok_or(HELP)?)?,
                "--key" => all.key = Some(args.next().ok_or(HELP)?.into()),
                other if other.starts_with('-') => return Err(HELP.into()),
                _ => all.words.push(arg),
            }
        }
        Ok(all)
    }

    fn percent(text: &str) -> Result<u8, Failure> {
        text.parse().ok().filter(|n| *n <= 100).ok_or_else(|| format!("{text} is no share: 0 to 100"))
    }

    fn run(options: &Options) -> Result<ExitCode, Failure> {
        let words: Vec<&str> = options.words.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["status"] => println!("{}", publish::status(&live()?)?.trim_end()),
            ["check"] => return check(),
            ["sign", "release", folder] => {
                let trust = Trust::here();
                keys::are_there(&trust)?;
                let head = commit::head(Path::new("."))?;
                let (folder, marks) = (Path::new(folder), trust.marks());
                let marks: Vec<&str> = marks.iter().map(String::as_str).collect();
                let builds = builds::find(folder, &head.version, &head.commit, &marks, installer::open_image)?;
                sign(options, |desk| {
                    tried::check(folder, &head.commit, &builds, desk.record.published().map(|s| &s.channel))?;
                    desk.release(&head, builds, To { share: options.share, needed: options.needed }, today()?)
                })?;
            }
            ["sign", "share", n] => {
                let share = percent(n)?;
                sign(options, |desk| desk.share(share))?;
            }
            ["sign", "pause"] => sign(options, |desk| desk.pause(true))?,
            ["sign", "resume"] => sign(options, |desk| desk.pause(false))?,
            ["publish"] => publish(options)?,
            ["seal", from, to] => seal(Path::new(from), Path::new(to), options.key.as_deref().ok_or(HELP)?)?,
            ["keygen", file] => for_the_app(&keys::make(Path::new(file))?),
            ["key", rest @ ..] => chip::run(rest)?,
            _ => return Err(HELP.into()),
        }
        Ok(ExitCode::SUCCESS)
    }

    fn live() -> Result<Live, Failure> {
        let version = env!("CARGO_PKG_VERSION").parse().map_err(String::from)?;
        Ok(Live::new(Trust::here(), version))
    }

    fn record() -> Result<Record, Failure> {
        Record::open(Path::new(record::PLACE))
    }

    fn check() -> Result<ExitCode, Failure> {
        let (code, said) = match publish::check(&live()?, &record()?) {
            Found::Same(said) => (0, said),
            Found::Differs(said) => (1, said),
            Found::NoAnswer(said) => (2, said),
        };
        println!("{said}");
        Ok(ExitCode::from(code))
    }

    /// Says what will be otherwise, has it signed and leaves the finished files. Nothing goes up.
    fn sign(options: &Options, plan: impl FnOnce(&Desk) -> Result<Plan, Failure>) -> Result<(), Failure> {
        let _alone = parcel::alone(Path::new(parcel::PLACE))?;
        let (live, mut record) = (live()?, record()?);
        let key: Box<dyn Key> = match &options.spare {
            Some(id) => Box::new(Elsewhere(by_id(id, live.trust())?)),
            None => chip::key(live.trust())?,
        };
        let desk = Desk { live: &live, record: &record, key: key.public(), mend: options.mend };
        let plan = plan(&desk)?;
        print!("{plan}");
        if options.dry {
            println!("Nothing was signed.");
            return Ok(());
        }
        let mut bytes = seal::unsigned(&plan.after, &key.public())?;
        if options.spare.is_none() {
            bytes = seal::seal(&bytes, key.as_ref(), live.trust())?.0;
        }
        // First of all: a serial that was signed is never used again, whatever goes wrong after this.
        let signed = Signed::new(&bytes)?;
        record.add(signed.clone())?;
        parcel::pack(Path::new(parcel::PLACE), &plan, &bytes, options.spare.is_none())?;
        if let Some(id) = &options.spare {
            let (place, file) = (parcel::PLACE, parcel::UNSIGNED);
            print!("{}", record::in_full(&signed, live.trust()));
            println!("Seal {place}/{file} where {id} is, and put channel.json beside it.");
        }
        println!("Next: aim-release publish");
        Ok(())
    }

    /// The public half of a key that is not here.
    struct Elsewhere(PublicKey);

    impl Key for Elsewhere {
        fn public(&self) -> PublicKey {
            self.0.clone()
        }

        fn sign(&self, _: &[u8]) -> Result<[u8; 64], Failure> {
            Err("this key is not on this computer".into())
        }
    }

    /// One of those the app at this commit carries. Which of them has to sign is for a person to say: after
    /// a theft it is the one that players know already, and not the new one behind it.
    fn by_id(id: &str, trust: &Trust) -> Result<PublicKey, Failure> {
        trust.key(id).cloned().ok_or_else(|| {
            let all = trust.keys().filter_map(|key| Some(PublicKey::read(&key)?.id()));
            let all: String = all.map(|id| format!("\n  {id}  {}", record::part(&id, trust))).collect();
            let said = if id.is_empty() { "--spare wants the id of a key" } else { "the app carries no such key" };
            if all.is_empty() { "the app carries no key".into() } else { format!("{said}. It has{all}") }
        })
    }

    fn publish(options: &Options) -> Result<(), Failure> {
        // Also while the question waits: what is agreed to is what goes up.
        let _alone = parcel::alone(Path::new(parcel::PLACE))?;
        let (live, mut record) = (live()?, record()?);
        let parcel = Parcel::open(Path::new(parcel::PLACE), live.trust())?;
        print!("{}", record::in_full(&parcel.signed, live.trust()));
        if options.dry {
            println!("Nothing was changed.");
            return Ok(());
        }
        if !agreed("Players get this.")? {
            return Err("Nothing was changed.".into());
        }
        let outside = Upload::new(Upload::place()?, live.trust().folder())?;
        let publisher = Publisher { live: &live, outside: &outside, nap: NAP };
        publisher.publish(&parcel, &mut record, &mut |step| println!("done: {step}"))?;
        println!("Now commit {}.", record::PLACE);
        Ok(())
    }

    fn seal(from: &Path, to: &Path, key: &Path) -> Result<(), Failure> {
        let trust = Trust::here();
        let bytes = fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?;
        seal::read(&bytes, &trust)?;
        let key = keys::load(key, &trust)?;
        print!("{}", record::in_full(&Signed::new(&bytes)?, &trust));
        if !agreed("This will be signed.")? {
            return Err("Nothing was signed.".into());
        }
        let (bytes, _) = seal::seal(&bytes, &key, &trust)?;
        fs::write(to, bytes).map_err(|e| format!("{}: {e}", to.display()))
    }

    fn agreed(what: &str) -> Result<bool, Failure> {
        print!("{what} Type yes to go on: ");
        let mut answer = String::new();
        std::io::stdout().flush().and_then(|()| std::io::stdin().read_line(&mut answer)).map_err(|e| e.to_string())?;
        Ok(answer.trim() == "yes")
    }

    fn today() -> Result<String, Failure> {
        let done = Command::new("date").args(["-u", "+%Y-%m-%d"]).output().map_err(|e| format!("date: {e}"))?;
        Ok(String::from_utf8_lossy(&done.stdout).trim().into())
    }

    fn for_the_app(public: &str) {
        println!("{public}");
        println!("This public half belongs into KEYS in engine/update/src/names.rs.");
    }

    #[cfg(target_os = "macos")]
    mod chip {
        use aim_release::enclave::{self, Chip};

        use super::*;

        pub fn key(trust: &Trust) -> Result<Box<dyn Key>, Failure> {
            // Of a build for tests alone, in which the chip would ask an owner who is not there.
            if let Some(file) = aim_update::trust::key_of_test() {
                return Ok(Box::new(keys::load(&file, trust)?));
            }
            Ok(Box::new(Chip::load(&keys::place()?, trust)?))
        }

        pub fn run(words: &[&str]) -> Result<(), Failure> {
            let place = |file: Option<&&str>| file.map_or_else(keys::place, |f| Ok(PathBuf::from(f)));
            match words {
                ["make", file @ ..] if file.len() < 2 => for_the_app(&enclave::make(&place(file.first())?)?),
                ["public", file @ ..] if file.len() < 2 => println!("{}", enclave::public_half(&place(file.first())?)?),
                _ => return Err(HELP.into()),
            }
            Ok(())
        }
    }

    #[cfg(not(target_os = "macos"))]
    mod chip {
        use super::*;

        const ELSEWHERE: &str = "the release key is in the owner's Mac, and never leaves it";

        pub fn key(_: &Trust) -> Result<Box<dyn Key>, Failure> {
            Err(ELSEWHERE.into())
        }

        pub fn run(_: &[&str]) -> Result<(), Failure> {
            Err(ELSEWHERE.into())
        }
    }
}
