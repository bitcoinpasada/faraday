//! The disk process's pipe, damaged (`docs/spec/07-tests.md` §7.4): the
//! answers and requests either side reads, and the frames they come in.

use faraday_files::proto::{Request, Response, receive};

/// The fuzz target's committed corpus: frames, requests and answers.
const SEEDS: [&[u8]; 12] = [
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/frames.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/request-0.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/request-1.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/request-2.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/request-3.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/request-4.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-0.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-1.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-2.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-3.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-4.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-5.bin"),
];

/// Invariant: No damaged request, answer or frame of the disk process's pipe makes its reader panic or hang, and whatever reads back is written again as the same value.
/// Regression: A length or count read from the pipe indexes past the frame's end, or a value is written in a form its reader takes for another.
/// Owner: domain
///
/// About two seconds in a debug build: a damaged length makes `receive` take, and wipe as it
/// drops, a buffer of up to a frame's limit.
#[test]
fn hostile_files_proto() {
    faraday_test_support::sweep("files_proto", &SEEDS, |data| {
        if let Ok(response) = Response::decode(data) {
            assert_eq!(Response::decode(&response.encode()), Ok(response));
        }
        if let Ok(request) = Request::decode(data) {
            assert_eq!(Request::decode(&request.encode()), Ok(request));
        }
        let mut stream = data;
        while let Ok(Some(_)) = receive(&mut stream) {}
    });
}
