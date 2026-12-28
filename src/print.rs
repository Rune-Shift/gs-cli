#![allow(dead_code)]

use std::process;

pub fn fprint(message: &str, exit_code: i32) -> ! {
    if exit_code == 0 {
        println!("{}", message);
    } else {
        eprintln!("{}", message);
    }

    process::exit(exit_code);
}
