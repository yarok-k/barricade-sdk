use std::ffi::OsString;

use clap::Parser;

#[derive(Parser, Debug, Clone, Default)]
#[command(version, about)]
pub struct Args {
    /// Пересобрать интерфейс и обновить список мониторов
    #[arg(short, long)]
    pub update: bool,

    /// Переключатель всплывающего окна демона
    #[arg(short, long)]
    pub switch: bool,
}

/// Разбирает переданные аргументы командной строки (`-u`/`--update`, `-s`/`--switch`).
pub fn parse(args: Vec<OsString>) -> Result<Args, clap::Error> {
    Args::try_parse_from(args)
}

/// Разбирает аргументы текущего процесса (`-u`/`--update`, `-s`/`--switch`).
pub fn parse_env() -> Args {
    Args::parse()
}
