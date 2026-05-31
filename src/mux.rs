use std::future::poll_fn;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::sync::Arc;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio_util::compat::{TokioAsyncReadCompatExt, FuturesAsyncReadCompatExt};
use yamux::{Config, Connection, Mode, Stream};

use crate::popcount::ObfuscatedStream;

type YamuxConnection = Connection<ObfuscatedStream<tokio_util::compat::Compat<TcpStream>>>;

pub struct MuxSession {
    connection: Arc<Mutex<YamuxConnection>>,
    inbound_rx: Option<tokio::sync::mpsc::Receiver<Stream>>,
}

impl MuxSession {
    pub async fn connect(
        addr: &str,
        obfuscated_packet_count: usize,
    ) -> Result<Self, crate::error::ZephyrError> {
        let stream = TcpStream::connect(addr).await?;
        let compat = stream.compat();
        let obfuscated = ObfuscatedStream::new(compat, obfuscated_packet_count);
        let config = Config::default();
        let connection = Connection::new(obfuscated, config, Mode::Client);
        let connection = Arc::new(Mutex::new(connection));

        let conn = connection.clone();
        tokio::spawn(async move {
            loop {
                let mut guard = conn.lock().await;
                match poll_fn(|cx| guard.poll_next_inbound(cx)).await {
                    Some(Ok(_stream)) => {
                        drop(_stream);
                    }
                    Some(Err(_)) | None => break,
                }
            }
        });

        Ok(Self {
            connection,
            inbound_rx: None,
        })
    }

    pub async fn bind(
        addr: &str,
        obfuscated_packet_count: usize,
    ) -> Result<Self, crate::error::ZephyrError> {
        let listener = tokio::net::TcpListener::bind(addr).await?;
        let (stream, _) = listener.accept().await?;
        let compat = stream.compat();
        let obfuscated = ObfuscatedStream::new(compat, obfuscated_packet_count);
        let config = Config::default();
        let connection = Connection::new(obfuscated, config, Mode::Server);
        let connection = Arc::new(Mutex::new(connection));

        let (tx, rx) = tokio::sync::mpsc::channel::<Stream>(64);

        let conn = connection.clone();
        tokio::spawn(async move {
            loop {
                let mut guard = conn.lock().await;
                match poll_fn(|cx| guard.poll_next_inbound(cx)).await {
                    Some(Ok(stream)) => {
                        drop(guard);
                        if tx.send(stream).await.is_err() {
                            break;
                        }
                    }
                    Some(Err(_)) | None => break,
                }
            }
        });

        Ok(Self {
            connection,
            inbound_rx: Some(rx),
        })
    }

    pub async fn open_stream(&self) -> Result<MuxStream, crate::error::ZephyrError> {
        let mut guard = self.connection.lock().await;
        let stream = poll_fn(|cx| guard.poll_new_outbound(cx))
            .await
            .map_err(|e| crate::error::ZephyrError::Yamux(e))?;
        Ok(MuxStream { inner: stream.compat() })
    }

    pub async fn accept_stream(&mut self) -> Result<Option<MuxStream>, crate::error::ZephyrError> {
        match self
            .inbound_rx
            .as_mut()
            .ok_or_else(|| {
                crate::error::ZephyrError::Tunnel(
                    "Cannot accept streams on client connection".into(),
                )
            })?
            .recv()
            .await
        {
            Some(stream) => Ok(Some(MuxStream { inner: stream.compat() })),
            None => Ok(None),
        }
    }
}

pub struct MuxStream {
    inner: tokio_util::compat::Compat<Stream>,
}

impl AsyncRead for MuxStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for MuxStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<Result<usize, std::io::Error>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<(), std::io::Error>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<(), std::io::Error>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}
