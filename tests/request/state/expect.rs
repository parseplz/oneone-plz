use oneone_plz::state::Framing;

use super::*;

#[test]
fn test_expect_continue_cl_pause_then_read_body() {
    let head = "POST /upload HTTP/1.1\r\n\
                Host: example.com\r\n\
                Expect: 100-continue\r\n\
                Content-Length: 5\r\n\r\n";
    let (mut buf, state) = poll_state_once::<OneRequestLine>(head.as_bytes());
    assert!(state.is_waiting_for_continue());
    assert!(!state.is_ended());
    assert_eq!(state.to_string(), "WaitingForContinue");
    assert!(matches!(state, State::WaitingForContinue(_, Framing::Length(5))));

    let mut cbuf = Cursor::new(&mut buf);
    cbuf.as_mut()
        .extend_from_slice(b"hello");
    let state = state
        .try_next(Event::Read(&mut cbuf))
        .unwrap();
    assert!(matches!(state, State::End(_)));
    let msg = state.try_into_frame().unwrap();
    let expected = "POST /upload HTTP/1.1\r\n\
                    Host: example.com\r\n\
                    Expect: 100-continue\r\n\
                    Content-Length: 5\r\n\r\n\
                    hello";
    assert_eq!(msg.into_bytes(), expected);
}

#[test]
fn test_expect_continue_cl_spurious_empty_read_unwraps_once() {
    let head = "POST /upload HTTP/1.1\r\n\
                Host: example.com\r\n\
                Expect: 100-continue\r\n\
                Content-Length: 5\r\n\r\n";
    let (mut buf, state) = poll_state_once::<OneRequestLine>(head.as_bytes());
    assert!(state.is_waiting_for_continue());

    let mut cbuf = Cursor::new(&mut buf);
    let state = state
        .try_next(Event::Read(&mut cbuf))
        .unwrap();
    assert!(!state.is_waiting_for_continue());
    assert!(matches!(state, State::ReadBodyContentLength(_, 5)));
}

#[test]
fn test_expect_continue_cl_pause_then_eof() {
    let head = "POST /upload HTTP/1.1\r\n\
                Host: example.com\r\n\
                Expect: 100-continue\r\n\
                Content-Length: 5\r\n\r\n";
    let res = poll_state_result_with_end::<OneRequestLine>(head.as_bytes());
    assert!(matches!(res, Err(Error::ContentLengthPartial(_))));
}

#[test]
fn test_expect_continue_chunked_pause_then_read_body() {
    let head = "POST /upload HTTP/1.1\r\n\
                Host: example.com\r\n\
                Expect: 100-continue\r\n\
                Transfer-Encoding: chunked\r\n\r\n";
    let (mut buf, state) = poll_state_once::<OneRequestLine>(head.as_bytes());
    assert!(matches!(state, State::WaitingForContinue(_, Framing::Chunked)));

    let mut cbuf = Cursor::new(&mut buf);
    cbuf.as_mut()
        .extend_from_slice(b"5\r\nhello\r\n0\r\n\r\n");
    let state = state
        .try_next(Event::Read(&mut cbuf))
        .unwrap();
    assert!(matches!(state, State::End(_)));
}

#[test]
fn test_expect_continue_chunked_pause_then_eof() {
    let head = "POST /upload HTTP/1.1\r\n\
                Host: example.com\r\n\
                Expect: 100-continue\r\n\
                Transfer-Encoding: chunked\r\n\r\n";
    let res = poll_state_result_with_end::<OneRequestLine>(head.as_bytes());
    assert!(matches!(res, Err(Error::ChunkReaderPartial(_))));
}

#[test]
fn test_expect_continue_case_comma_list_and_multiple_headers() {
    let list_head = "POST /upload HTTP/1.1\r\n\
                     Host: example.com\r\n\
                     Expect: custom, 100-CONTINUE\r\n\
                     Content-Length: 5\r\n\r\n";
    let (_, state) = poll_state_once::<OneRequestLine>(list_head.as_bytes());
    assert!(state.is_waiting_for_continue());

    let multi_head = "POST /upload HTTP/1.1\r\n\
                      Host: example.com\r\n\
                      Expect: custom\r\n\
                      Expect: 100-continue\r\n\
                      Content-Length: 5\r\n\r\n";
    let (_, state) = poll_state_once::<OneRequestLine>(multi_head.as_bytes());
    assert!(state.is_waiting_for_continue());
}

#[test]
fn test_expect_continue_negative_cases() {
    let cl_zero = "POST /upload HTTP/1.1\r\n\
                   Host: example.com\r\n\
                   Expect: 100-continue\r\n\
                   Content-Length: 0\r\n\r\n";
    let (_, state) = poll_state_once::<OneRequestLine>(cl_zero.as_bytes());
    assert!(matches!(state, State::End(_)));

    let get_req = "GET / HTTP/1.1\r\n\
                   Host: example.com\r\n\
                   Expect: 100-continue\r\n\r\n";
    let (_, state) = poll_state_once::<OneRequestLine>(get_req.as_bytes());
    assert!(matches!(state, State::End(_)));

    let http_10 = "POST /upload HTTP/1.0\r\n\
                   Host: example.com\r\n\
                   Expect: 100-continue\r\n\
                   Content-Length: 5\r\n\r\n";
    let (_, state) = poll_state_once::<OneRequestLine>(http_10.as_bytes());
    assert!(matches!(state, State::ReadBodyContentLength(_, 5)));

    let prefix_tok = "POST /upload HTTP/1.1\r\n\
                      Host: example.com\r\n\
                      Expect: 100-continued\r\n\
                      Content-Length: 5\r\n\r\n";
    let (_, state) = poll_state_once::<OneRequestLine>(prefix_tok.as_bytes());
    assert!(matches!(state, State::ReadBodyContentLength(_, 5)));

    let with_full_body = "POST /upload HTTP/1.1\r\n\
                          Host: example.com\r\n\
                          Expect: 100-continue\r\n\
                          Content-Length: 5\r\n\r\n\
                          hello";
    let (_, state) =
        poll_state_once::<OneRequestLine>(with_full_body.as_bytes());
    assert!(matches!(state, State::End(_)));

    let with_partial_body = "POST /upload HTTP/1.1\r\n\
                             Host: example.com\r\n\
                             Expect: 100-continue\r\n\
                             Content-Length: 5\r\n\r\n\
                             he";
    let (_, state) =
        poll_state_once::<OneRequestLine>(with_partial_body.as_bytes());
    assert!(matches!(state, State::ReadBodyContentLength(_, 3)));
}

#[test]
fn test_expect_continue_ignored_on_response() {
    let res = "HTTP/1.1 200 OK\r\n\
               Content-Length: 5\r\n\
               Expect: 100-continue\r\n\r\n";
    let (_, state) = poll_state_once::<OneResponseLine>(res.as_bytes());
    assert!(matches!(state, State::ReadBodyContentLength(_, 5)));
}
