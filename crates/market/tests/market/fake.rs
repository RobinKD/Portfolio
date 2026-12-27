//! A server on this computer that answers like the real ones, or badly.

use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

pub struct Answer {
    pub status: u16,
    pub header: String,
    pub body: Vec<u8>,
    /// Between the first byte of the body and the rest.
    pub delay: Duration,
}

pub fn status(status: u16) -> Answer {
    Answer {
        status,
        header: "X-Test: yes".to_owned(),
        body: b"{}".to_vec(),
        delay: Duration::ZERO,
    }
}

pub fn ok(body: impl Into<Vec<u8>>) -> Answer {
    let body = body.into();
    Answer {
        body,
        ..status(200)
    }
}

pub struct Fake {
    pub address: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    /// Answers each request by its path and query.
    pub fn new(answer: impl Fn(&str) -> Answer + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (seen, answer) = (requests.clone(), Arc::new(answer));
        thread::spawn(move || {
            for stream in listener.incoming() {
                let (seen, answer) = (seen.clone(), answer.clone());
                // The client may hang up in the middle.
                thread::spawn(move || serve(stream.ok()?, &seen, &*answer).ok());
            }
        });
        Self { address, requests }
    }

    /// Text of the requests so far, with their headers.
    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

fn serve(
    mut stream: TcpStream,
    seen: &Mutex<Vec<String>>,
    answer: &dyn Fn(&str) -> Answer,
) -> std::io::Result<()> {
    let mut request = String::new();
    let mut reader = BufReader::new(stream.try_clone()?);
    while !request.ends_with("\r\n\r\n") {
        if reader.read_line(&mut request)? == 0 {
            return Ok(());
        }
    }
    let path = request.split(' ').nth(1).unwrap().to_owned();
    seen.lock().unwrap().push(request);
    let answer = answer(&path);
    write!(
        stream,
        "HTTP/1.1 {} Test\r\nContent-Length: {}\r\nConnection: close\r\n{}\r\n\r\n",
        answer.status,
        answer.body.len(),
        answer.header
    )?;
    let (first, rest) = answer.body.split_at(answer.body.len().min(1));
    stream.write_all(first)?;
    stream.flush()?;
    thread::sleep(answer.delay);
    stream.write_all(rest)
}
