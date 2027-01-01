use super::*;

fn page(ids: std::ops::Range<i64>) -> Result<(u16, Vec<u8>), Trouble> {
    let titles: Vec<String> = ids.map(|id| format!(r#"{{"id":{id},"name":"Show {id}","original_name":"Serie {id}","first_air_date":"2024-05-0{}"}}"#, id % 9)).collect();
    Ok((200, format!(r#"{{"results":[{},{{"id":"odd"}}]}}"#, titles.join(",")).into_bytes()))
}

#[test]
fn two_pages_are_asked_for_and_a_title_counts_once() {
    let mut asked = Vec::new();
    let found = read(Kind::Shows, |path| { asked.push(path.to_owned()); page(if asked.len() == 1 { 1..21 } else { 20..40 }) }).unwrap();
    assert_eq!(asked, ["/3/trending/tv/day?page=1", "/3/trending/tv/day?page=2"]);
    assert_eq!(found.iter().map(|t| t.id).collect::<Vec<_>>(), (1..40).collect::<Vec<_>>());
    assert_eq!(found[0], Popular { id: 1, names: vec!["Show 1".into(), "Serie 1".into()], year: Some(2024) });
}

#[test]
fn a_page_that_fails_costs_only_itself_and_a_first_one_says_why() {
    let mut pages = [page(1..21), Err(Trouble::Unreachable)].into_iter();
    assert_eq!(read(Kind::Films, |_| pages.next().unwrap()).unwrap().len(), 20);
    for (answer, why) in [(Ok((401, Vec::new())), Trouble::SignedOut), (Ok((500, Vec::new())), Trouble::Refused),
        (Ok((200, b"<html>".to_vec())), Trouble::Unreadable), (Err(Trouble::Unreachable), Trouble::Unreachable)] {
        let mut asked = 0;
        assert_eq!(read(Kind::Films, |_| { asked += 1; answer.clone() }), Err(why));
        assert_eq!(asked, 1);
    }
}

/// The address carries neither the key nor anything of whoever asks.
#[test]
fn an_address_names_a_list_and_a_page() {
    assert_eq!(path(Kind::Films, 1), "/3/trending/movie/day?page=1");
}

/// What goes out, and nothing else of ours goes with it.
#[test]
fn the_request_carries_the_key_and_says_nothing_of_who_asks() {
    use std::io::{Read, Write};
    let _guard = plx_base::testlock::serial();
    assert!(plx_net::net::global_init());
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    let asked = std::thread::spawn(move || (1..=PAGES).map(|n| {
        let (mut stream, _) = server.accept().unwrap();
        let (mut text, mut buf) = (String::new(), [0; 1024]);
        while !text.contains("\r\n\r\n") { let n = stream.read(&mut buf).unwrap(); text.push_str(std::str::from_utf8(&buf[..n]).unwrap()); }
        let body = page(n as i64 * 100..n as i64 * 100 + 20).unwrap().1;
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
        stream.write_all(&body).unwrap();
        text
    }).collect::<Vec<_>>());
    assert_eq!(fetch(&base, "a-key", Kind::Shows).unwrap().len(), 40);
    for request in asked.join().unwrap() {
        assert!(request.contains("Authorization: Bearer a-key\r\n") && !request.to_lowercase().contains("x-plex"), "{request}");
    }
}
