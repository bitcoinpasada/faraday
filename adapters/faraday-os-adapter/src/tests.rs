//! The Starter's operating-system adapter: its answers, the facts it tells, and what it reads.

mod asks;
#[cfg(unix)]
mod computer;
mod readings;
