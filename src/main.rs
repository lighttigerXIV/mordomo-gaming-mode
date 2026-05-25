use std::{
    env::{self, temp_dir},
    error::Error,
    fs,
    path::PathBuf,
    process::Command,
    vec,
};

use mordomo_core::{
    communication::handle_plugin_messages,
    core::{Action, Entry, RunOnPlugin},
    settings::is_dark_theme,
    utils::send_notification,
};
use regex::Regex;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let path = temp_dir().join("gaming-mode");

    handle_plugin_messages(
        "gaming-mode",
        |_| {
            if !path.exists() {
                return vec![get_enable_entry()];
            }

            let content = fs::read_to_string(&path).unwrap();

            if content == "true" {
                return vec![get_disable_entry()];
            } else if content == "false" {
                return vec![get_enable_entry()];
            } else {
                panic!("WTF!");
            }
        },
        |action_message| {
            let outputs_result = Command::new("kscreen-doctor").arg("-o").output().unwrap();
            let outputs = remove_bs(&String::from_utf8_lossy(&outputs_result.stdout).to_string());
            let outputs_split: Vec<&str> = outputs.split("\n").collect();

            let mut screen_id = -1;
            let mut gaming_quality_id = -1;
            let mut work_quality_id = -1;
            let mut screen_found = false;

            for line in outputs_split {
                if line.starts_with("Output:") {
                    let line = line.to_string();
                    let monitors_split = line.split_whitespace().collect::<Vec<&str>>();

                    if monitors_split.get(2).unwrap() == &"HDMI-A-1" {
                        screen_id = monitors_split.get(1).unwrap().parse().unwrap();
                        screen_found = true;
                    }
                }

                if line.starts_with("Modes:") && screen_found {
                    let line = line.to_string();
                    let modes_split = line.split_whitespace().collect::<Vec<&str>>();

                    for mode in modes_split {
                        let mode = mode.to_string();
                        let mode_split = mode.split(":").collect::<Vec<&str>>();
                        let mode_id = mode_split.get(0).unwrap().to_string();
                        let resolution = mode_split.get(1).unwrap().to_string();

                        if resolution.starts_with("2560x1440@1") {
                            work_quality_id = mode_id.parse().unwrap();
                        }

                        if resolution.starts_with("1920x1080@1") {
                            gaming_quality_id = mode_id.parse().unwrap();
                        }
                    }

                    break;
                }
            }

            if action_message.action == "enable" {
                fs::write(&path, "true").unwrap();

                Command::new("kscreen-doctor")
                    .arg(format!("output.{screen_id}.mode.{gaming_quality_id}"))
                    .spawn()
                    .unwrap();

                Command::new("kwriteconfig6")
                    .args([
                        "--file",
                        "kwinrc",
                        "--group",
                        "Plugins",
                        "--key",
                        "krohnkiteEnabled",
                        "false",
                    ])
                    .spawn()
                    .unwrap();

                Command::new("qdbus6")
                    .args(["qdbus6", "org.kde.KWin", "/KWin", "reconfigure"])
                    .spawn()
                    .unwrap();

                send_notification("Gaming Mode", "Gaming Mode Enabled").unwrap();
            }

            if action_message.action == "disable" {
                fs::write(&path, "false").unwrap();

                Command::new("kscreen-doctor")
                    .arg(format!("output.{screen_id}.mode.{work_quality_id}"))
                    .spawn()
                    .unwrap();

                Command::new("kwriteconfig6")
                    .args([
                        "--file",
                        "kwinrc",
                        "--group",
                        "Plugins",
                        "--key",
                        "krohnkiteEnabled",
                        "true",
                    ])
                    .spawn()
                    .unwrap();

                send_notification("Gaming Mode", "Gaming Mode Disabled").unwrap();
            }
        },
        |_| {},
    )
    .await?;

    Ok(())
}

fn remove_bs(input: &str) -> String {
    let re = Regex::new(r"\x1b\[[0-9;]*[mK]").unwrap();
    re.replace_all(input, "")
        .into_owned()
        .replace("\t", "")
        .to_owned()
}

fn get_icon(name: &str, dark_mode: bool) -> PathBuf {
    let exe_path = env::current_exe().expect("Failed to get exe path");
    let path = exe_path.parent().expect("Failed to get parent");

    return if dark_mode {
        path.join(format!("icons/{}-darkmode.svg", &name))
    } else {
        path.join(format!("icons/{}.svg", &name))
    };
}

fn get_enable_entry() -> Entry {
    Entry::new("Enable Gaming Mode")
        .set_icon_path(get_icon("controller", is_dark_theme().unwrap()))
        .set_action(Action::RunOnPlugin(RunOnPlugin::new(
            "gaming-mode",
            "enable",
        )))
}

fn get_disable_entry() -> Entry {
    Entry::new("Disable Gaming Mode")
        .set_icon_path(get_icon("laptop", is_dark_theme().unwrap()))
        .set_action(Action::RunOnPlugin(RunOnPlugin::new(
            "gaming-mode",
            "disable",
        )))
}
