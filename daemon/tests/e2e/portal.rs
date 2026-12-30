//! A stand-in for the session bus and the portal behind it, which gives every
//! permission prompt the same answer.

use std::collections::HashMap;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};

use anyhow::Result;
use zbus::blocking::{MessageIterator, connection};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

#[derive(Clone, Copy)]
pub enum Answer {
    Allow = 0,
    Decline = 1,
}

type AccessDialog = (
    OwnedObjectPath,
    String,
    String,
    String,
    String,
    String,
    HashMap<String, OwnedValue>,
);

/// Serve the bus at `socket`. The receiver gets the title of each prompt.
pub fn serve(socket: &Path, answer: Answer) -> Result<Receiver<String>> {
    let listener = UnixListener::bind(socket)?;
    let (sender, titles) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            // The daemon closes the connection after each prompt, which ends
            // the exchange with an error.
            let _ = reply(stream, answer, &sender);
        }
    });
    Ok(titles)
}

fn reply(stream: UnixStream, answer: Answer, titles: &Sender<String>) -> Result<()> {
    let messages: MessageIterator = connection::Builder::async_io_unix_stream(stream)
        .server(zbus::Guid::generate())?
        .p2p()
        .build_message_iterator()?;
    let connection = zbus::blocking::Connection::from(&messages);
    for message in messages {
        let message = message?;
        let header = message.header();
        match header.member().map(|member| member.as_str()) {
            Some("Hello") => connection.reply(&header, &":1.1")?,
            Some("AccessDialog") => {
                let (_, _, _, title, _, _, _): AccessDialog = message.body().deserialize()?;
                titles.send(title)?;
                connection.reply(&header, &(answer as u32, HashMap::<&str, Value>::new()))?;
            }
            _ => {}
        }
    }
    Ok(())
}
