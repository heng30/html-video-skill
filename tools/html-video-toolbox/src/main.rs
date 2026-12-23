mod asr;
mod check;
mod motion;
mod quality;
mod selftest;
mod state;
mod text;
mod timeline;
mod tts;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "html-video-toolbox",
    version,
    about = "article-video pipeline: checks / state / tts / asr / motion"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// milestone state: status / done / reset
    State {
        #[command(subcommand)]
        cmd: state::Command,
    },
    /// document checks: script / speech / tts-text
    Check(check::Args),
    /// per-sentence TTS + silence trim + audio concat + SRT
    Tts(tts::Args),
    /// transcribe voice/*.wav and compare with speech.tts.txt
    Asr(asr::Args),
    /// re-measure voice/*.wav against the reference anchor, audio untouched
    TtsAudit(tts::AuditArgs),
    /// animated shots (motion.html) -> final-dyn.mp4, frame-accurate seek rendering
    Motion(motion::Args),
    /// model-free selftest
    Selftest,
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let cli = Cli::parse();
    let result = match cli.command {
        Command::State { cmd } => state::run(cmd),
        Command::Check(args) => check::run(args),
        Command::Tts(args) => tts::run(args),
        Command::Asr(args) => asr::run(args),
        Command::TtsAudit(args) => tts::audit(args),
        Command::Motion(args) => motion::run(args),
        Command::Selftest => selftest::run(),
    };
    if let Err(err) = result {
        eprintln!("{err:#}");
        std::process::exit(1);
    }
}
