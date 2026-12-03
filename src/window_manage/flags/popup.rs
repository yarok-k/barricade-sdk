use std::ffi::OsString;

use clap::Parser;

#[derive(Parser, Debug, Clone, Default)]
#[command(version, about)]
pub struct Args {
    /// Переключатель: запустить, если не запущено; завершить, если уже запущено
    #[arg(short, long)]
    pub switch: bool,
}

/// Возвращает `true`, если в переданных аргументах указан `-s` / `--switch`.
pub fn parse(args: Vec<OsString>) -> Result<bool, clap::Error> {
    Ok(Args::try_parse_from(args)?.switch)
}

/// Разбирает аргументы текущего процесса и возвращает значение флага `-s` / `--switch`.
pub fn parse_env() -> bool {
    Args::parse().switch
}
