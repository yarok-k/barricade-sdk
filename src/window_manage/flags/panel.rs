use std::ffi::OsString;

use clap::Parser;

#[derive(Parser, Debug, Clone, Default)]
#[command(version, about)]
pub struct Args {
    /// Пересобрать интерфейс и обновить список мониторов
    #[arg(short, long)]
    pub update: bool,
}

/// Возвращает `true`, если в переданных аргументах указан `-u` / `--update`.
pub fn parse(args: Vec<OsString>) -> Result<bool, clap::Error> {
    Ok(Args::try_parse_from(args)?.update)
}

/// Разбирает аргументы текущего процесса и возвращает значение флага `-u` / `--update`.
pub fn parse_env() -> bool {
    Args::parse().update
}
