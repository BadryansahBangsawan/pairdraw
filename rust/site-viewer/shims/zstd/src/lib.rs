//! `zstd::stream::read::Decoder` on `ruzstd`. Compression is refused: the viewer writes no file.

pub mod bulk {
    /// The viewer never compresses.
    pub fn compress(_source: &[u8], _level: i32) -> std::io::Result<Vec<u8>> {
        Err(std::io::Error::other("the viewer writes no file"))
    }
}

pub mod stream {
    pub mod read {
        use std::io::{Error, ErrorKind, Read, Result};

        use ruzstd::decoding::errors::{FrameDecoderError, ReadFrameHeaderError};
        use ruzstd::decoding::{FrameDecoder, StreamingDecoder};

        /// Reads every frame of `data` one after the other, as the C stream decoder does.
        pub struct Decoder<'a> {
            rest: &'a [u8],
            frame: Option<StreamingDecoder<&'a [u8], FrameDecoder>>,
        }

        fn failed(error: impl std::fmt::Display) -> Error {
            Error::new(ErrorKind::InvalidData, error.to_string())
        }

        impl<'a> Decoder<'a> {
            pub fn with_buffer(data: &'a [u8]) -> Result<Self> {
                Ok(Self { rest: data, frame: None })
            }
        }

        impl Read for Decoder<'_> {
            fn read(&mut self, out: &mut [u8]) -> Result<usize> {
                if out.is_empty() {
                    return Ok(0);
                }
                loop {
                    if let Some(frame) = &mut self.frame {
                        let read = frame.read(out).map_err(failed)?;
                        if read > 0 {
                            return Ok(read);
                        }
                        let Some(done) = self.frame.take() else { continue };
                        self.rest = done.into_inner();
                    }
                    if self.rest.is_empty() {
                        return Ok(0);
                    }
                    match StreamingDecoder::new(self.rest) {
                        Ok(frame) => self.frame = Some(frame),
                        Err(FrameDecoderError::ReadFrameHeaderError(
                            ReadFrameHeaderError::SkipFrame { length, .. },
                        )) => {
                            let skipped = 8 + length as usize;
                            self.rest = self.rest.get(skipped..).unwrap_or(&[]);
                        }
                        Err(error) => return Err(failed(error)),
                    }
                }
            }
        }
    }
}
