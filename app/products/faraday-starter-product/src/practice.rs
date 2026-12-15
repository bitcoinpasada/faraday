//! What Practice takes, from the published samples (03 §11, A33; `main`'s `Samples::handouts`,
//! `public` and `nodes`). The Starter builds it once and gives it in the `Mode` of a Practice
//! build of its Demo, as Faraday Demo's product does; a product crate depends on no other, so
//! this is that crate's function, kept the same.

use std::sync::OnceLock;

use faraday_kernel::{Handout, PracticeSamples, SAMPLE_AEZEED, SampleText, SignerSamples};
use faraday_samples::SAMPLES;
use faraday_samples::types::SampleForm;

/// The samples Practice takes, worked out once and kept for the process.
pub fn practice_samples() -> &'static PracticeSamples {
    static SET: OnceLock<PracticeSamples> = OnceLock::new();
    SET.get_or_init(|| {
        let handouts: Vec<Handout> = SAMPLES
            .keys
            .iter()
            .filter(|k| !k.word.is_empty())
            .filter_map(|k| {
                Some(Handout {
                    name: k.word,
                    words: k.count,
                    plain: k.plain?,
                    with_passphrase: k.with_passphrase?,
                })
            })
            .collect();
        let public: Vec<[u8; 4]> = SAMPLES
            .keys
            .iter()
            .flat_map(|k| [k.plain, k.with_passphrase])
            .flatten()
            .collect();
        let nodes: Vec<[u8; 33]> = SAMPLES
            .keys
            .iter()
            .filter_map(|k| k.node)
            .chain(SAMPLES.inputs.hsm.iter().map(|h| h.node))
            .chain(SAMPLES.inputs.hsm_words_nodes.iter().copied())
            .collect();
        // What each sample key is typed as, for Use a sample.
        let texts: Vec<SampleText> = SAMPLES
            .keys
            .iter()
            .filter(|k| !k.parts.is_empty())
            .map(|k| SampleText {
                form: match k.form {
                    SampleForm::Form(f) => f.code(),
                    SampleForm::Aezeed => SAMPLE_AEZEED,
                },
                parts: k.parts,
                plain: k.plain,
                with_passphrase: k.with_passphrase,
            })
            .collect();
        PracticeSamples {
            handouts: handouts.leak(),
            texts: texts.leak(),
            public: public.leak(),
            nodes: nodes.leak(),
            // Check a signer's sample pairs, which both its scanners offer (`docs/MODES.md` §5.3).
            signer: Some(Box::leak(Box::new(SignerSamples {
                sent: SAMPLES.inputs.signer_sent,
                returned: SAMPLES.inputs.signer_returned,
                elsewhere_sent: SAMPLES.inputs.signer_elsewhere_sent,
                elsewhere_returned: SAMPLES.inputs.signer_elsewhere_returned,
            }))),
        }
    })
}
