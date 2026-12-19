use std::error::Error;

// Each error's message leaves its cause out, so the chain reads once:
// "the engine would not start: the GPU would not open: out of memory".
#[must_use]
pub fn chain(error: &(dyn Error + 'static)) -> String {
    let mut links = vec![error.to_string()];
    let mut next = error.source();
    while let Some(link) = next {
        links.push(link.to_string());
        next = link.source();
    }
    links.join(": ")
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fmt;

    use super::chain;

    #[derive(Debug)]
    struct Failure {
        message: &'static str,
        cause: Option<Box<Self>>,
    }

    impl fmt::Display for Failure {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.message)
        }
    }

    impl Error for Failure {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            let cause: &(dyn Error + 'static) = self.cause.as_deref()?;
            Some(cause)
        }
    }

    const fn failure(message: &'static str, cause: Option<Box<Failure>>) -> Failure {
        Failure { message, cause }
    }

    #[test]
    fn each_cause_is_read_once_from_the_top() {
        let memory = failure("out of memory", None);
        let gpu = failure("the GPU would not open", Some(Box::new(memory)));
        let engine = failure("the engine would not start", Some(Box::new(gpu)));
        assert_eq!(
            chain(&engine),
            "the engine would not start: the GPU would not open: out of memory"
        );
    }

    #[test]
    fn an_error_with_no_cause_is_its_own_chain() {
        assert_eq!(chain(&failure("no GPU", None)), "no GPU");
    }
}
