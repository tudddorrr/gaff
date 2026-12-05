mod support;

use std::net::TcpListener;

use support::{runner, shot, shows, temp_dir, texts};

#[test]
fn offline_at_start() {
    shows("A fresh app finds no server and says so, without a terminal.");
    let mut test = runner(None, &temp_dir("discovery-offline"));

    shot(&mut test);
    let text = texts(&mut test).join("\n");
    shot(&mut test);

    assert!(text.contains("not connected"), "{text}");
    assert!(text.contains("no gaff server on this computer"), "{text}");
}

#[test]
fn finds_a_running_server() {
    shows("With a server running, the app finds its port on its own and reports connected.");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let mut test = runner(Some(url.clone()), &temp_dir("discovery-online"));

    shot(&mut test);
    let text = texts(&mut test).join("\n");
    shot(&mut test);

    assert!(text.contains("connected"), "{text}");
    assert!(text.contains(&url), "{text}");
}
