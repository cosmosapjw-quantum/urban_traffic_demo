//! K08: conservative, full-span boundary guard for K07 route consumers.
use super::*;
fn full_span(span: Span, rank: u64, delivered: u64) -> bool {
    span.lo == 0 && span.hi == rank && delivered == 0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_partial_span_cannot_change_the_route() {
        let rank = 7680;
        assert!(full_span(
            Span {
                owner: 0,
                lo: 0,
                hi: rank
            },
            rank,
            0
        ));
        assert!(!full_span(
            Span {
                owner: 0,
                lo: 0,
                hi: rank - 1
            },
            rank,
            0
        ));
        assert!(!full_span(
            Span {
                owner: 0,
                lo: 1,
                hi: rank
            },
            rank,
            0
        ));
        assert!(!full_span(
            Span {
                owner: 0,
                lo: 0,
                hi: rank
            },
            rank,
            1
        ));
    }
}
