#!/usr/bin/env python3
"""Tests of the cross-check harness itself, not of Faraday: the
shortcuts it takes must give the answers the references give, and the
number of workers, the Python they run under and the progress it writes
must not change a case, an answer or the report.

    python3 -I -B tools/crosscheck/test_harness.py      (`just crosscheck-test`)

Standard library and the vendored references only; no Rust, no network:
the pool's tests run areas of their own against a stand-in command
written in Python. `crosscheck-identity.sh` runs the real areas with the
Rust command under one and several workers and compares their reports.
"""

import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
import pathlib

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import area_tx  # noqa: E402


class TxJudges(unittest.TestCase):
    """The tx area's judges are heard together: one judge's wrong answer
    is a disagreement, whichever judge is wrong."""

    def test_a_judge_that_differs_is_named(self):
        ok = ("ok", "aa")
        for named in ([("btclib", ("ok", "bb")), ("core", ok)],
                      [("btclib", ok), ("core", ("err", "refused"))]):
            self.assertIn("judges_differ", area_tx.agreed(named))

    def test_judges_that_agree_give_their_answer(self):
        self.assertEqual(area_tx.agreed([("btclib", ("ok", "aa")), ("core", ("ok", "aa"))]), "aa")
        with self.assertRaises(area_tx.Refused):
            area_tx.agreed([("btclib", ("err", "x")), ("core", ("err", "y"))])


class CompileBip379Rules(unittest.TestCase):
    """python-bip380's `and_b` and `thresh` each differ from BIP 379's in a
    rule, and the compile area's allowance admits those rules and nothing
    else."""

    KEYS = ("0337a81055b1531de97da188bd663ce16ad4abd4f96f94cee6f53af1a2ec357206",
            "03500eed94442c618b1d839c8a0c387cbd0ff72e125ccfb7f45e7adebb3c90f49c",
            "029dc690a96f1b5cbe46a9a0894a3a978a009c19cb7ea1193a82578e81c9baf6c6",
            "02c59714a43affeddb6ce4ef7f154cc461c4aae39894080767bb0ceab0ae1d3aa6",
            "02103900c53b39753a17ec37193da877dc0ca635db4ef6a12744bb38362a120fe2")

    def thresh(self, second):
        a, b, c, d, e = self.KEYS
        first = f"jc:and_v(v:pk({a}),or_i(pk_h({b}),pk_k({c})))"
        return f"thresh(1,{first},{second.format(d=d, e=e)})"

    def test_both_sides_signed_is_the_difference(self):
        import area_compile as ac
        text = self.thresh("a:and_b(pk({d}),s:pk({e}))")
        self.assertFalse(ac.bip380_sane(ac.fr.Node.from_str(text, False)))
        self.assertTrue(ac.sane_under_bip379_rules(text, False))

    def test_a_side_with_no_signature_stays_malleable(self):
        import area_compile as ac
        text = self.thresh("a:and_b(pk({d}),adv:older(1))")
        self.assertFalse(ac.bip380_sane(ac.fr.Node.from_str(text, False)))
        self.assertFalse(ac.sane_under_bip379_rules(text, False))

    def test_or_c_over_a_signed_thresh_is_the_difference(self):
        import area_compile as ac
        a, b, c, d, _ = self.KEYS
        text = (f"t:or_c(thresh(1,or_i(tv:pkh({a}),pk({b})),"
                f"snj:and_v(v:pk({c}),after(1))),v:pkh({d}))")
        self.assertFalse(ac.bip380_sane(ac.fr.Node.from_str(text, False)))
        self.assertTrue(ac.sane_under_bip379_rules(text, False))

    def test_a_thresh_spent_with_no_signature_stays_not_sane(self):
        import area_compile as ac
        text = self.thresh("andv:older(1)")
        self.assertFalse(ac.bip380_sane(ac.fr.Node.from_str(text, False)))
        self.assertFalse(ac.sane_under_bip379_rules(text, False))

    def test_a_signed_part_behind_l_is_the_difference(self):
        import area_compile as ac
        a, b, c, d, _ = self.KEYS
        text = (f"thresh(1,nl:and_v(vc:or_i(pk_h({a}),pk_h({b})),after(1)),"
                f"a:and_b(pk({c}),s:pk({d})))")
        self.assertFalse(ac.bip380_sane(ac.fr.Node.from_str(text, False)))
        self.assertTrue(ac.sane_under_bip379_rules(text, False))

    def thresh_inside_a_thresh(self, inner):
        a, b, c, d, _ = self.KEYS
        return f"thresh(2,{inner.format(a=a, b=b)},a:pkh({c}),a:pkh({d}))"

    def test_a_thresh_of_one_inside_a_thresh_is_read_again(self):
        import area_compile as ac
        text = self.thresh_inside_a_thresh("thresh(1,pkh({a}),a:pkh({b}))")
        with self.assertRaises(TypeError):
            ac.fr.Node.from_str(text, False)
        node = ac.read_miniscript(text, False)
        self.assertTrue(ac.read_again(node))
        self.assertTrue(ac.bip380_sane(node))
        names = {bytes.fromhex(key): i for i, key in enumerate(self.KEYS)}
        self.assertEqual(ac.lift(node, names)[:2], ("atleast", 2))

    def test_a_miniscript_read_the_first_time_is_not_counted(self):
        import area_compile as ac
        text = self.thresh_inside_a_thresh("pkh({a})")
        self.assertFalse(ac.read_again(ac.read_miniscript(text, False)))

    def test_a_thresh_of_one_keeps_the_locks_of_its_parts(self):
        import area_compile as ac
        text = self.thresh_inside_a_thresh("thresh(1,pkh({a}),andv:older(144))")
        node = ac.read_miniscript(text, False)
        self.assertTrue(node.subs[0].rel_heightlocks)
        self.assertFalse(node.subs[0].abs_heightlocks)
        self.assertTrue(node.rel_heightlocks)

    def test_an_error_with_another_cause_still_raises(self):
        import area_compile as ac
        with self.assertRaises(Exception):
            ac.read_miniscript("thresh(1,pkh(zz))", False)

    def test_only_the_opcodes_are_respelled(self):
        import area_compile as ac
        from bip380.utils.script import CScript
        key = "9c69" * 16
        script = CScript(bytes.fromhex("20" + key + "9c69" + "ac"))
        self.assertEqual(ac.numequalverify_spelled(script).hex(), "20" + key + "9d" + "ac")

    def test_the_rules_are_put_back(self):
        import area_compile as ac
        theirs = ac.fr.AndB, ac.fr.Thresh, ac.fr.Just0
        ac.sane_under_bip379_rules(self.thresh("a:and_b(pk({d}),s:pk({e}))"), False)
        ac.read_miniscript(self.thresh_inside_a_thresh("thresh(1,pkh({a}),a:pkh({b}))"), False)
        self.assertEqual((ac.fr.AndB, ac.fr.Thresh, ac.fr.Just0), theirs)


class Corpus(area_tx.Tx):
    """The tx area's transaction writer, without a Rust process."""

    def __init__(self, seed):
        self.rng = random.Random(seed)


# The sign area's corpus case 806 of seed 4fde5465b6aeebd4007b9500d6cbd4f7 at
# scale 10 (test keys only): input 0 spends a taproot tree by a leaf whose
# key is the held master's; input 1 is a 3-of-3 `wsh(multi)` of three
# foreign keys, and that wallet is the one registered.
PSBT_806 = (
    "70736274ff0100a60200000002b5017bbab78b1076507ebdd970183409797b22fe8663e9979f5b34c200a32f"
    "cb000000000012010000483c4d9d7ed63e58feb34d8cab19e6b897e5e7ea0bfcba0dcc15d5e7bd0811750000"
    "000000ffffffff02128f100100000000225120eebed9d55988cc0366b481a7f8936a49a72821c7f9753143d1"
    "01b164713fa5947757a501000000001600149ed42e0ef69e40e07f81c3f3bf3eb1878a8c7cdf000000000001"
    "005e020000000146b57f3e3e3321877281fde1b56551e3d644b4c65f35a3f4fc4e6f962c1f09850200000000"
    "ffffffff0164ec8d01000000002251208f0777a555add2697b5eb826dad03c1c942e8ca80486988fcca5324e"
    "2716e4a20000000001012b64ec8d01000000002251208f0777a555add2697b5eb826dad03c1c942e8ca80486"
    "988fcca5324e2716e4a201172050929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803a"
    "c0011820fb2bff21e244df19174964d26003ab8621b78fea29c763d2f6063ef1a8d7c33a2215c050929b74c1"
    "a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac02720fc380b9443690a26d1f11903ef8b82"
    "6feae0afdc512328b067a5a1ed91c9763cad02f800b2c02116fc380b9443690a26d1f11903ef8b826feae0af"
    "dc512328b067a5a1ed91c9763c3901fb2bff21e244df19174964d26003ab8621b78fea29c763d2f6063ef1a8"
    "d7c33ae48f8ccd570000800100008001000080000000000a1007000001005e0200000001c6b91dfeb241843a"
    "3f4b3058a10cc93e927b6835169727a70266d0094ff5608b0100000000ffffffff01b0312801000000002200"
    "20af315513c8ed303f9b9e399164ae45ebc4e87649f85396623ce1d3308c2fdd1f0000000001012bb0312801"
    "00000000220020af315513c8ed303f9b9e399164ae45ebc4e87649f85396623ce1d3308c2fdd1f0105695321"
    "03f35e098c8adc63d01e231b35e50aab262172e0831b9bea812cbbc6b63ad7986b2103d20e79d9121f783c8d"
    "6deb9a64c76bc1325c82c3fbe5f1e10527f0b03b517b8f210282973c20f36878021940ccb5673275cce13ba3"
    "50f7c5666da9d1c5f8972b1fb553ae220603f35e098c8adc63d01e231b35e50aab262172e0831b9bea812cbb"
    "c6b63ad7986b1c9528394d3000008001000080ffa300800200008001000000f9f00b00220603d20e79d9121f"
    "783c8d6deb9a64c76bc1325c82c3fbe5f1e10527f0b03b517b8f1c86fdfbee300000800100008031ff0d8002"
    "00008001000000f9f00b0022060282973c20f36878021940ccb5673275cce13ba350f7c5666da9d1c5f8972b"
    "1fb51c1ec83cd73000008001000080fde90f800200008001000000f9f00b0001030401000000220203f35e09"
    "8c8adc63d01e231b35e50aab262172e0831b9bea812cbbc6b63ad7986b473044022076d967867a1966dbdb2d"
    "04be72cade33ebe937ddda3165bde45de1f9ff3483c3022073d61576d31c2b17290ca4ddb6896af1c54b86b2"
    "b029014ac6c641d43af902b401000000"
)
SEED_806 = '7e86f8a940e38ca66997f25243f4d06a3f1c3c0ceed9e375eafe80c06d9e9381ce263f5304c2185b4659a65b6bfd48b1cfeeff89394ebf7432ae8202ea6084fc'
WALLET_806 = (
    'wsh(multi(3,[9528394d/48h/1h/41983h/2h]tpubDF8beRG2wC9rwThwDHQjQnjb9LYN7nTjiXi4SaPWaBp2n'
    'e9j4iLSxHtZ37Nx9kZxG9ekjhmGhxttFCwheRZKHwumS3rysPCWGBek3fXBjHL/<0;1>/*,[86fdfbee/48h/1h/'
    '917297h/2h]tpubDDv9beKVA9rikKJsrbsRXHiRJxvCvtvwG5R8bRaJQm6VibiBFAMJPgiz3dNSuY8FpHi1vktqg'
    'G6L8odRGKFvh5LeaVbqU4v26hkZgYGPeb3/<0;1>/*,[1ec83cd7/48h/1h/1042941h/2h]tpubDFLDZEG1gxUt'
    'R5EaEdoGRHRznWHKUYFCWywtsFEqHbGt4qNPhepCAZ7aJDNfGQJUKVH8fuJwuTzZ6xtUeD6t1wXqKeWueAXSexY2'
    'vkJiect/<0;1>/*))'
)


class SignParticipation(unittest.TestCase):
    """A taproot tree or a miniscript takes part, and is signed, only
    through a registered wallet whose script it is (F135, F136, F141), as
    Faraday's inspection counts it; another wallet registered beside it
    does not. These are the area's own rules (`area_sign.policy`), which
    need no Bitcoin Core."""

    def test_a_wallet_beside_a_tree_it_does_not_give_takes_no_part(self):
        import area_sign as A
        import bip32_ref
        master = bip32_ref.master(bytes.fromhex(SEED_806), test=True)
        masters = {master.fingerprint(): master}
        raw = bytes.fromhex("".join(PSBT_806))
        wallet = "".join(WALLET_806)
        # The case made input 0's one leaf, a key under a timelock, from
        # this miniscript (under BIP 341's unspendable internal key).
        A.SCRIPTS.add("and_v(v:pk(fc380b9443690a26d1f11903ef8b826feae0afdc512328b067a5a1ed91c9763c),"
                      "older(248))", True)
        _, ins, _, tx = A.parse(raw)
        inputs = [A.Input(m, tx, i) for i, m in enumerate(ins)]
        self.assertEqual([i.kind for i in inputs], ["tr-script", "p2wsh-multi"])
        self.assertFalse(A.several_keys(inputs[0]))
        self.assertFalse(A.wallet_gives(wallet, inputs[0], masters))
        self.assertFalse(any(A.takes_part(i, masters, [wallet]) for i in inputs))
        for wallets in ([wallet], []):
            with self.assertRaises(A.Known) as refused:
                A.policy(raw, masters, wallets)
            self.assertEqual(refused.exception.kind, "NoParticipatingKey")

    def leaf_spend(self, key_path):
        """A held master's `pk(K)` leaf under BIP 341's unspendable
        internal key, `K` at m/86'/1'/0'/0/1, spent alone or after a
        BIP-86 key-path input of the same master at m/86'/1'/0'/0/0: the
        master, the PSBT, and the leaf's wallet."""
        import area_sign as A
        import bip32_ref
        H = bip32_ref.HARDENED
        master = bip32_ref.master(bytes(range(32)), test=True)
        fp = master.fingerprint()
        account = [86 + H, 1 + H, 0 + H]
        ins, tx = [], A.CTransaction()
        tx.version = 2
        if key_path:
            x = master.derive(account + [0, 0]).pub[1:]
            ins.append([(b"\x01", A.CTxOut(100_000, A.p2tr(x, None)[0]).serialize()),
                        (b"\x17", x),
                        (b"\x16" + x, A.ser_compact(0) + A.ser_origin(fp, account + [0, 0]))])
        x = master.derive(account + [0, 1]).pub[1:]
        nums = bytes.fromhex(A.NUMS_HEX)
        script = A.SCRIPTS.add(f"pk({x.hex()})", True)
        info = A.taproot_construct_safe(nums, [("l0", script)])
        leaf = info.leaves["l0"]
        control = bytes([A.TAPSCRIPT | info.negflag]) + nums + leaf.merklebranch
        ins.append([(b"\x01", A.CTxOut(100_000, bytes(info.scriptPubKey)).serialize()),
                    (b"\x17", nums), (b"\x18", info.merkle_root),
                    (b"\x15" + control, script + bytes([A.TAPSCRIPT])),
                    (b"\x16" + x, A.ser_compact(1) + leaf.leaf_hash
                     + A.ser_origin(fp, account + [0, 1]))])
        for j in range(len(ins)):
            tx.vin.append(A.CTxIn(A.COutPoint(j + 1, 0), b"", 0xFFFFFFFF))
        tx.vout = [A.CTxOut(100_000 * len(ins) - 2_000, A.p2wpkh(bytes(20)))]
        raw = A.write([(b"\x00", tx.serialize_without_witness())], ins, [[]])
        xpub = master.derive(account).neuter().serialize()
        wallet = f"tr({A.NUMS_HEX},pk([{fp.hex()}/86h/1h/0h]{xpub}/<0;1>/*))"
        return {fp: master}, raw, wallet

    def test_a_leaf_without_its_wallet_is_left_unsigned_beside_a_signed_input(self):
        import area_sign as A
        masters, raw, wallet = self.leaf_spend(True)
        self.assertEqual(A.policy(raw, masters, [])[2], {1})
        self.assertEqual(A.policy(raw, masters, [wallet])[2], set())

    def test_a_leaf_without_its_wallet_alone_takes_no_part(self):
        import area_sign as A
        masters, raw, wallet = self.leaf_spend(False)
        with self.assertRaises(A.Known) as refused:
            A.policy(raw, masters, [])
        self.assertEqual(refused.exception.kind, "NoParticipatingKey")
        self.assertEqual(A.policy(raw, masters, [wallet])[2], set())


class BtclibFinalizer(unittest.TestCase):
    """`area_sign` asks btclib's finalizer for the scriptSig and witness
    of every input Faraday finalizes, and fails on a wrong answer."""

    NAMES = ("finalize-or-b", "finalize-multi-smallest", "finalize-thresh-tie")

    def vector(self, name, suffix=""):
        import area_sign as A
        text = (A.ROOT / f"tools/vectors/psbt/{name}{suffix}.psbt").read_text()
        return A.base64.b64decode(text.strip())

    def test_btclib_gives_faradays_final_scripts(self):
        import area_sign as A
        for name in self.NAMES:
            tally = {}
            self.assertIsNone(A.btclib_differs(self.vector(name), self.vector(name, "-final"),
                                               tally=tally), name)
            self.assertGreater(tally["judged"], 0, name)

    def test_a_wrong_btclib_answer_is_found(self):
        import area_sign as A
        for name in self.NAMES:
            def wrong(raw, i, sig=b"", spent=None):
                got = A.btclib_final(raw, i, sig, spent)
                return [got[0], got[1], got[2][:-2] + ("00" if got[2][-2:] != "00" else "01")]
            found = A.btclib_differs(self.vector(name), self.vector(name, "-final"), final=wrong)
            self.assertIsNotNone(found, name)


class SweepSecondLineage(unittest.TestCase):
    """`area_sign` asks python-ecdsa and btclib about every sweep, and
    fails on a wrong answer from either."""

    WIF = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn"
    G = "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"

    def test_btclib_reads_a_wif_and_refuses_a_broken_one(self):
        import area_sign as A
        self.assertEqual(A.btclib_wif(self.WIF, "mainnet"), (1, True, bytes.fromhex(self.G)))
        broken = self.WIF[:-1] + ("a" if self.WIF[-1] != "a" else "b")
        with self.assertRaises(Exception):
            A.btclib_wif(broken, "mainnet")

    def test_python_ecdsa_finds_a_wrong_first_nonce_signature(self):
        import lineage
        d, digest = 12345, bytes(range(32))
        der = lineage.ecdsa_first(d, digest)
        pub = lineage.ecdsa.SigningKey.from_secret_exponent(
            d, curve=lineage.ecdsa.SECP256k1).get_verifying_key().to_string("compressed")
        lineage.check_ecdsa(d, pub, digest, der, "first")
        wrong = der[:-1] + bytes([der[-1] ^ 1])
        with self.assertRaises(AssertionError):
            lineage.check_ecdsa(d, pub, digest, wrong, "first")

    def test_btclib_signs_a_sweep_python_ecdsa_verifies(self):
        import area_sign as A
        import lineage
        d = 0xC0FFEE
        pub = A.bip32_ref.point(d)
        spk = A.p2wpkh(A.bip32_ref.hash160(pub))
        prev = A.CTransaction()
        prev.version = 2
        prev.vin = [A.CTxIn(A.COutPoint(7, 0), b"", 0xFFFFFFFF)]
        prev.vout = [A.CTxOut(50_000, spk)]
        tx = A.CTransaction()
        tx.vin = [A.CTxIn(A.COutPoint(prev.txid_int, 0), b"", 0xFFFFFFFD)]
        tx.vout = [A.CTxOut(40_000, A.p2wpkh(bytes(20)))]
        raw = A.write([(b"\x00", tx.serialize_without_witness())],
                      [[(b"\x00", prev.serialize_without_witness()),
                        (b"\x01", A.CTxOut(50_000, spk).serialize())]], [[]])
        signed = A.btclib_sweep(raw, d, pub)
        _, ins, _, _ = A.parse(signed)
        (sig,) = [v for k, v in ins[0] if k == b"\x02" + pub]
        digest = A.Input(ins[0], tx, 0).ecdsa_sighash(tx, 1)
        self.assertTrue(lineage.ecdsa_verifies(pub, digest, sig[:-1]))
        self.assertFalse(lineage.ecdsa_verifies(pub, bytes(32), sig[:-1]))


class Bip39Words(unittest.TestCase):
    """`area_bip39` hands python-mnemonic its wordlists as `Words`: the
    same words, and `index` and `in` answer as the plain list's do."""

    def test_words_answer_as_the_list_does(self):
        import area_bip39
        for lang in range(len(area_bip39.LANGUAGES)):
            words = area_bip39.mnemonic(lang).wordlist
            plain = list(words)
            self.assertIsInstance(words, area_bip39.Words)
            self.assertEqual(len(plain), 2048)
            for w in plain + ["", "zzzz", plain[0] + "x", plain[-1].upper()]:
                self.assertEqual(w in words, w in plain)
                if w in plain:
                    self.assertEqual(words.index(w), plain.index(w))
                else:
                    with self.assertRaises(ValueError):
                        words.index(w)


class MusigKept(unittest.TestCase):
    """`area_musig` keeps the reference's point multiplications: a kept
    answer is the one the reference computes again."""

    def test_kept_answers_are_the_references(self):
        import area_musig
        R = area_musig.R
        rng = random.Random("test-harness-musig")
        points = [None, R.G] + [area_musig._point_mul(R.G, rng.randrange(1, R.n)) for _ in range(3)]
        for _ in range(12):
            P, k = rng.choice(points), rng.choice([0, 1, R.n - 1, R.n, rng.randrange(2**256)])
            first = R.point_mul(P, k)
            self.assertEqual(first, area_musig._point_mul(P, k))
            self.assertEqual(R.point_mul(P, k), first)
        self.assertIs(R.point_mul, area_musig.point_mul)


class TaprootKept(unittest.TestCase):
    """`area_taproot` keeps the reference's key tweaks: a kept answer is
    the one the reference computes again, refusals included."""

    def test_kept_answers_are_the_references(self):
        import area_taproot as T
        rng = random.Random("test-harness-taproot")
        keys = [T.K.compute_xonly_pubkey(rng.randbytes(32))[0] for _ in range(3)]
        keys.append(bytes(32))  # no point
        tweaks = [rng.randbytes(32) for _ in range(3)] + [b"\xff" * 32]  # past the order
        for _ in range(3):
            for k in keys:
                for t in tweaks:
                    self.assertEqual(T.tweak_add_pubkey(k, t), T._tweak_add_pubkey(k, t))
        self.assertIs(T.S.tweak_add_pubkey, T.tweak_add_pubkey)
        with self.assertRaises(AssertionError):
            T.tweak_add_pubkey(b"short", tweaks[0])

    def test_btclibs_kept_tweak_is_its_own(self):
        import area_taproot as T
        rng = random.Random("test-harness-taproot-btclib")
        kept = T.btclib_taproot.pub_key_tweak_add_var
        plain = kept.__wrapped__
        keys = [T.K.compute_xonly_pubkey(rng.randbytes(32))[0] for _ in range(2)] + [bytes(32)]
        tweaks = [rng.randrange(1, 2**255) for _ in range(2)] + [2**256 - 1]
        for _ in range(2):
            for k in keys:
                for t in tweaks:
                    def answer(fn):
                        try:
                            return fn(k, t)
                        except Exception as e:  # noqa: BLE001
                            return type(e)
                    self.assertEqual(answer(kept), answer(plain))


class ReviewJudges(unittest.TestCase):
    """`area_review` stops when Core's wallet and btclib say different
    things of an output's change claim."""

    def test_a_wrong_core_answer_stops_the_area(self):
        import area_review as R
        claim = (1, 3)
        R.agree_change("ours", claim, claim)
        R.agree_change("spoof", claim, None)
        R.agree_change("spoof", claim, (1, 4))
        for btclib, core in [("ours", None), ("ours", (0, 3)), ("spoof", claim)]:
            with self.assertRaises(AssertionError):
                R.agree_change(btclib, claim, core)


class SchemaRefusals(unittest.TestCase):
    """The Rust command's requests and answers are held to `schema.json`: what does not fit
    stops the run at once with a named error. The stand-in answers every request it is sent
    with one fixed line, and notes that it was sent one."""

    KEYS = ["0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798",
            "02c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"]

    def rust(self, answer):
        import common
        d = pathlib.Path(tempfile.mkdtemp(prefix="faraday-crosscheck-schema-"))
        self.addCleanup(shutil.rmtree, d, True)
        self.sent = d / "sent"
        exe = d / "stand-in"
        exe.write_text(
            "#!/usr/bin/env python3\n"
            "import json, sys\n"
            "for line in sys.stdin:\n"
            f"    open({str(self.sent)!r}, 'a').write(line)\n"
            f"    out = {answer!r}\n"
            "    out['id'] = json.loads(line)['id']\n"
            "    print(json.dumps(out), flush=True)\n")
        exe.chmod(0o755)
        r = common.Rust(str(exe), "musig")
        self.addCleanup(r.proc.stdout.close)
        self.addCleanup(r.close)
        return r

    def refused(self, side, kind, call, answer=None):
        import schema
        r = self.rust({"ok": {"pubkeys": self.KEYS}} if answer is None else answer)
        with self.assertRaises(schema.SchemaError) as e:
            call(r)
        self.assertEqual((e.exception.side, e.exception.kind), (side, kind), str(e.exception))
        return e.exception

    def test_a_request_that_fits_is_answered(self):
        r = self.rust({"ok": {"pubkeys": self.KEYS}})
        self.assertEqual(r.call("musig.key_sort", pubkeys=self.KEYS), ("ok", {"pubkeys": self.KEYS}))

    def test_a_request_missing_a_field_is_refused_and_not_sent(self):
        e = self.refused("request", "missing_field", lambda r: r.call("musig.key_sort"))
        self.assertIn("pubkeys", e.path)
        self.assertFalse(self.sent.exists())

    def test_a_request_with_a_field_of_the_wrong_type_is_refused_and_not_sent(self):
        self.refused("request", "wrong_type", lambda r: r.call("musig.key_sort", pubkeys="02"))
        self.refused("request", "wrong_type", lambda r: r.call("musig.key_sort", pubkeys=["zz"]))
        self.assertFalse(self.sent.exists())

    def test_a_request_with_a_field_the_schema_lacks_is_refused_and_not_sent(self):
        self.refused("request", "unexpected_field",
                     lambda r: r.call("musig.key_sort", pubkeys=self.KEYS, extra=1))
        self.assertFalse(self.sent.exists())

    def test_a_request_of_an_op_in_no_area_is_refused_and_not_sent(self):
        self.refused("request", "unknown_op", lambda r: r.call("musig.nothing", pubkeys=self.KEYS))
        self.assertFalse(self.sent.exists())

    def test_an_answer_of_the_wrong_type_is_refused(self):
        self.refused("answer", "wrong_type", lambda r: r.call("musig.key_sort", pubkeys=self.KEYS),
                     {"ok": {"pubkeys": "02"}})

    def test_an_answer_missing_a_field_is_refused(self):
        self.refused("answer", "missing_field", lambda r: r.call("musig.key_sort", pubkeys=self.KEYS),
                     {"ok": {}})

    def test_an_answer_with_a_field_the_schema_lacks_is_refused(self):
        self.refused("answer", "unexpected_field",
                     lambda r: r.call("musig.key_sort", pubkeys=self.KEYS),
                     {"ok": {"pubkeys": self.KEYS, "more": True}})

    def test_an_answer_of_neither_shape_is_refused(self):
        for answer in ({"ok": {"pubkeys": self.KEYS}, "err": "x"}, {}, {"err": 5}):
            self.refused("answer", "bad_envelope" if len(answer) != 1 else "wrong_type",
                         lambda r: r.call("musig.key_sort", pubkeys=self.KEYS), answer)

    def test_a_refusal_is_still_an_answer(self):
        r = self.rust({"err": "NotAKey"})
        self.assertEqual(r.call("musig.key_sort", pubkeys=self.KEYS), ("err", "NotAKey"))


FAKE_SCHEMA = json.dumps({"ops": {
    "fake.hash": {"request": {"data": "hex"}, "answer": {"h": "hex"}},
    "fake.len": {"request": {"data": "hex"}, "answer": {"n": "int"}}}})

STAND_IN = r'''#!/usr/bin/env python3
"""The stand-in for the Rust command: sha256 and length, one request a
line; told to sabotage an operation, it answers that one wrongly."""
import hashlib, json, os, sys
bad = os.environ.get("FARADAY_CROSSCHECK_SABOTAGE")
for line in sys.stdin:
    req = json.loads(line)
    data = bytes.fromhex(req.get("data", ""))
    if req["op"] == "fake.hash":
        out = {"ok": {"h": hashlib.sha256(data).hexdigest()}}
    elif req["op"] == "fake.len":
        out = {"ok": {"n": len(data)}} if data[:1] != b"\xff" else {"err": "refused"}
    else:
        out = {"fatal": "unknown op"}
    if bad == req["op"] and "ok" in out:
        out = {"ok": {"wrong": True}}
    out["id"] = req["id"]
    print(json.dumps(out), flush=True)
'''

AREA_MODULE = r'''
"""Areas of the harness's own tests: one that agrees, one whose answers
lead to its next draws, one that disagrees at a case of its corpus."""
import hashlib
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).parent / "a"))
import clash
from common import Area

assert clash.WHO == "a", "another area's clash"


def h(data):
    return {"h": hashlib.sha256(data).hexdigest()}


def n(data):
    if data[:1] == b"\xff":
        raise ValueError("refused")
    return {"n": len(data)}


class Alpha(Area):
    name = "alpha"
    LOOPS = (("corpus", 300), ("chain", 40))

    def prelude(self):
        for d in (b"", b"abc", bytes(64)):
            self.compare("fake.hash", {"data": d.hex()}, lambda: h(d))
        self.compare("fake.len", {"data": "ff"}, lambda: n(b"\xff"))

    def case_corpus(self):
        d = self.randbytes(self.rng.randint(0, 40))
        self.compare("fake.hash", {"data": d.hex()}, lambda: h(d))
        if self.rng.random() < 0.3:
            self.compare("fake.len", {"data": d.hex()}, lambda: n(d))
            self.known += d[:1] == b"\xff"

    def case_chain(self):
        d = self.randbytes(8)
        for _ in range(self.rng.randint(1, 5)):
            got = self.need(self.compare("fake.hash", {"data": d.hex()}, lambda: h(d)), "hash")
            d = bytes.fromhex(got["h"])[: 1 + self.rng.randrange(32)]

    def coda(self):
        self.compare("fake.len", {"data": self.randbytes(5).hex()}, lambda: {"n": 5})


class Beta(Area):
    name = "beta"
    LOOPS = (("corpus", 400),)

    def prelude(self):
        self.compare("fake.len", {"data": "00"}, lambda: n(b"\x00"))

    def case_corpus(self):
        d = self.randbytes(self.rng.randint(1, 20))
        wrong = self.rng.randrange(150) == 0
        self.compare("fake.len", {"data": d.hex()},
                     lambda: {"n": len(d) + 1} if wrong else n(d))
'''

GAMMA_MODULE = r'''
"""An area whose reference is a module named like another area's, as
two areas' references are (`reference`, `bip32`): it must run in a
process of its own."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).parent / "g"))
import clash
from common import Area

assert clash.WHO == "g", "another area's clash"


class Gamma(Area):
    name = "gamma"
    LOOPS = (("corpus", 30),)

    def prelude(self):
        self.compare("fake.len", {"data": "00"}, lambda: {"n": 1})

    def case_corpus(self):
        d = self.randbytes(3)
        self.compare("fake.len", {"data": d.hex()}, lambda: {"n": len(d)})
'''

AREAS_JSON = {
    "alpha": ["fake_areas", "Alpha", "fake.hash", 2],
    "beta": ["fake_areas", "Beta", "fake.len", 1],
    "gamma": ["fake_gamma", "Gamma", "fake.len", 1],
}

TIMES = [(re.compile(r"\(\d+(\.\d+)? s\)"), "(T s)"), (re.compile(r"after \d+(\.\d+)? s"), "after T s")]


def untimed(text):
    for pattern, repl in TIMES:
        text = pattern.sub(repl, text)
    return text


class Pool(unittest.TestCase):
    """The pool against areas of its own: the report reads the same for
    any number of workers and under PyPy, and the progress follows it."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = pathlib.Path(tempfile.mkdtemp(prefix="crosscheck-test-"))
        (cls.tmp / "fake_areas.py").write_text(AREA_MODULE)
        (cls.tmp / "areas.json").write_text(json.dumps(AREAS_JSON))
        (cls.tmp / "schema.json").write_text(FAKE_SCHEMA)
        cls.rust = cls.tmp / "stand-in"
        cls.rust.write_text(STAND_IN)
        cls.rust.chmod(0o755)
        (cls.tmp / "fake_gamma.py").write_text(GAMMA_MODULE)
        for who in ("a", "g"):
            (cls.tmp / who).mkdir()
            (cls.tmp / who / "clash.py").write_text(f"WHO = {who!r}\n")

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp)

    def run_crosscheck(self, *args, progress=None, python=sys.executable):
        cmd = [python, "-I", "-B", str(HERE / "crosscheck.py"), "--rust", str(self.rust),
               "--test-areas", str(self.tmp), "--allow-network", "--seed", "test-seed",
               "--progress", str(progress or ""), *args]
        return subprocess.run(cmd, capture_output=True, text=True, timeout=600)

    def test_the_report_is_the_same_for_any_number_of_workers(self):
        runs = {j: self.run_crosscheck("--jobs", str(j), "--python", "cpython") for j in (1, 4, 7)}
        one = untimed(runs[1].stdout)
        self.assertIn("self-test alpha: caught a wrong fake.hash", one)
        self.assertIn("self-test beta: caught a wrong fake.len", one)
        self.assertIn("alpha: ", one)
        self.assertIn("BETA" if False else "beta: MISMATCH", one)
        self.assertRegex(one, r"at case corpus:\d+ ")
        for j, r in runs.items():
            self.assertEqual(r.returncode, 1, r.stderr)
            self.assertEqual(untimed(r.stdout), one, f"--jobs {j}")

    def test_a_case_alone_gives_its_disagreement(self):
        r = self.run_crosscheck("--jobs", "3", "--python", "cpython")
        case = re.search(r"at case (corpus:\d+) ", r.stdout).group(1)
        report = re.search(r"DISAGREEMENT in beta.*?reference: [^\n]*", r.stdout, re.S).group(0)
        alone = self.run_crosscheck("--area", "beta", "--case", case, "--no-self-test",
                                    "--python", "cpython")
        self.assertEqual(alone.returncode, 1)
        self.assertIn(report, alone.stdout)

    def test_the_progress_follows_the_run(self):
        folder = self.tmp / "progress"
        r = self.run_crosscheck("--jobs", "2", "--python", "cpython", "--log-every", "0.05",
                                progress=folder)
        log = (folder / "progress.log").read_text()
        # Between events, a line on the whole run at the interval asked.
        self.assertRegex(log, r"run: \d+ of 770 cases, [\d.]+ a second, \d of 2 workers busy")
        for line in ("crosscheck: seed test-seed", "self-test: 3 areas",
                     "self-test alpha: caught a wrong fake.hash", "self-test: every area caught",
                     "run: 3 areas", "gamma: done, 30 of 30 cases", "alpha: started, 340 cases", "beta: started, 400 cases",
                     "alpha: done, 340 of 340 cases", "beta: DISAGREEMENT at case corpus:",
                     "beta: MISMATCH at case corpus:", "crosscheck: FAILED"):
            self.assertIn(line, log)
        p = json.loads((folder / "progress.json").read_text())
        self.assertEqual(p["phase"], "failed")
        self.assertEqual(p["areas"]["alpha"]["state"], "done")
        self.assertEqual(p["areas"]["alpha"]["cases_done"], 340)
        self.assertEqual(p["areas"]["beta"]["state"], "failed")
        self.assertEqual((folder / "report.txt").read_text(), r.stdout)
        status = subprocess.run([sys.executable, "-I", str(HERE / "status.py"), "--dir",
                                 str(folder)], capture_output=True, text=True)
        self.assertIn("crosscheck: failed; seed test-seed", status.stdout)
        self.assertIn("DISAGREEMENT", status.stdout)
        # Writing the progress changes nothing in the report.
        quiet = self.run_crosscheck("--jobs", "2", "--python", "cpython")
        self.assertEqual(untimed(quiet.stdout), untimed(r.stdout))

    def test_the_record_names_a_release_tree_with_the_manifest_left_out_and_no_other(self):
        repo = self.tmp / "repo"
        (repo / "tools/crosscheck").mkdir(parents=True)
        (repo / "docs/crypto").mkdir(parents=True)
        script = repo / "tools/crosscheck/record.py"
        shutil.copy(HERE / "record.py", script)
        lock, code = repo / "docs/crypto/actions.toml", repo / "code.rs"
        lock.write_text("before\n")
        code.write_text("code\n")

        def git(*args):
            return subprocess.run(["git", "-C", str(repo), *args],
                                  check=True, capture_output=True, text=True).stdout.strip()

        def named(*tree):
            return subprocess.run([sys.executable, "-I", "-B", str(script), "tree", *tree],
                                  capture_output=True, text=True)

        def staged_tree():
            git("add", "-A")
            return git("write-tree")

        git("init", "-q")
        ran = named().stdout.strip()
        lock.write_text("stamped\n")
        self.assertEqual(named(staged_tree()).stdout.strip(), ran)
        code.write_text("changed\n")
        self.assertNotEqual(named(staged_tree()).stdout.strip(), ran)
        self.assertNotEqual(named("no-such-commit").returncode, 0)

    def test_a_fresh_run_writes_the_release_record(self):
        folder = self.tmp / "record" / "crosscheck"
        r = self.run_crosscheck("--fresh", "--scale", "1", "--jobs", "2", "--python", "cpython",
                                progress=folder)
        record = (folder.parent / "crosscheck-record.txt").read_text()
        self.assertEqual(r.returncode, 1)
        # A fresh disagreement is kept in the progress folder, outside the
        # tree the record names.
        self.assertTrue((folder / "found" / "beta-test-seed.json").is_file())
        self.assertFalse((HERE / "found").exists())
        self.assertRegex(record, r"inputs:\n  shared [0-9a-f]{64}\n  alpha [0-9a-f]{64}\n")
        for line in ("tree cross-checked ", "seed test-seed", "scale 1.0", " UTC", "alpha: pass, 340 cases",
                     "beta: mismatch", "tools/reference/bbqr  commit ",
                     "result: first disagreement in beta at case corpus:"):
            self.assertIn(line, record)
        self.assertRegex(record, r"tools/reference/core  commit .* sha256 [0-9a-f]{64}")
        # No path of this machine, and the same record twice but for the date.
        self.assertNotIn(str(HERE.parents[1]), record)
        self.assertNotIn(str(self.tmp), record)
        self.run_crosscheck("--fresh", "--scale", "1", "--jobs", "2", "--python", "cpython",
                                    progress=folder)
        dated = re.compile(r"^date .*$", re.M)
        self.assertEqual(dated.sub("", (folder.parent / "crosscheck-record.txt").read_text())
                         , dated.sub("", record))
        # A run of one area is not a release's.
        (folder.parent / "crosscheck-record.txt").unlink()
        self.run_crosscheck("--fresh", "--area", "alpha", "--jobs", "2", "--python", "cpython",
                            progress=folder)
        self.assertFalse((folder.parent / "crosscheck-record.txt").exists())

    @unittest.skipUnless(shutil.which("pypy3"), "no pypy3 on the PATH")
    def test_pypy_gives_the_same_report(self):
        cpython = self.run_crosscheck("--jobs", "3", "--python", "cpython")
        pypy = self.run_crosscheck("--jobs", "3", "--python", "pypy")
        self.assertEqual(untimed(pypy.stdout), untimed(cpython.stdout))


COMBINE_AREA = r'''
"""An area of its own module, for the combined runs' tests: its answers
are the stand-in's, but for one case when WRONG is set."""
import combine_shared
from common import Area

WRONG = {wrong}


class {cls}(Area):
    name = "{name}"
    LOOPS = (("corpus", 60),)

    def prelude(self):
        self.compare("fake.len", {{"data": "00"}}, lambda: {{"n": combine_shared.ONE}})

    def case_corpus(self):
        d = self.randbytes(self.rng.randint(1, 9))
        off = WRONG and self.case_at == ("corpus", 7)
        self.compare("fake.len", {{"data": d.hex()}}, lambda: {{"n": len(d) + off}})
'''


class CombineFixture(unittest.TestCase):
    """Two areas, a stand-in Rust program and a first run to combine with."""

    def setUp(self):
        made = tempfile.TemporaryDirectory()
        self.addCleanup(made.cleanup)
        self.tmp = pathlib.Path(made.name)
        self.areas = self.tmp / "areas"
        self.areas.mkdir()
        (self.areas / "schema.json").write_text(FAKE_SCHEMA)
        (self.areas / "areas.json").write_text(json.dumps({
            "left": ["combine_left", "Left", "fake.len", 1],
            "right": ["combine_right", "Right", "fake.len", 1]}))
        (self.areas / "combine_shared.py").write_text("ONE = 1\n")
        self.area("left", wrong=False)
        self.area("right", wrong=True)
        self.rust = self.tmp / "stand-in"
        self.rust.write_text(STAND_IN)
        self.rust.chmod(0o755)
        self.folder = self.tmp / "out" / "crosscheck"
        self.earlier = self.tmp / "earlier"
        self.script = HERE / "crosscheck.py"

    def area(self, name, wrong):
        (self.areas / f"combine_{name}.py").write_text(COMBINE_AREA.format(
            wrong=wrong, cls=name.capitalize(), name=name))

    def run_crosscheck(self, *args):
        cmd = [sys.executable, "-I", "-B", str(self.script), "--rust", str(self.rust),
               "--test-areas", str(self.areas), "--allow-network", "--jobs", "2",
               "--python", "cpython", "--progress", str(self.folder), *args]
        return subprocess.run(cmd, capture_output=True, text=True, timeout=600)

    def first_run(self):
        """A fresh run in which right disagrees, its record and report
        copied aside as run.sh's next start would clear them."""
        r = self.run_crosscheck("--fresh", "--seed", "combine-seed", "--scale", "1")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("right: MISMATCH", r.stdout)
        self.earlier.mkdir()
        shutil.copy(self.folder.parent / "crosscheck-record.txt", self.earlier)
        shutil.copy(self.folder / "report.txt", self.earlier)
        return self.earlier / "crosscheck-record.txt"


class Combine(CombineFixture):
    """A release's cross-check made of two runs at one seed (F239): the
    second runs the areas whose own files changed or that failed, takes
    the rest from the first, and refuses when it cannot be one run."""

    def test_a_combined_run_takes_an_unchanged_area_and_runs_the_changed_one(self):
        record = self.first_run()
        first = (self.earlier / "report.txt").read_text()
        left = re.search(r"^  left: \d+ answers agree.*$", first, re.M).group(0)
        self.area("right", wrong=False)
        r = self.run_crosscheck("--combine", str(record))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("crosscheck: seed combine-seed, scale 1.0, areas right\n", r.stdout)
        self.assertIn("self-test right: caught", r.stdout)
        self.assertNotIn("self-test left", r.stdout)
        self.assertIn("taken from it: left\n", r.stdout)
        self.assertIn(left + " [run of ", r.stdout)
        self.assertIn("every answer agrees", r.stdout)
        combined = (self.folder.parent / "crosscheck-record.txt").read_text()
        self.assertRegex(combined, r"areas:\n  left: pass, 60 cases, \d+ answers, 0 known "
                                   r"differences\n  right: pass, 60 cases")
        self.assertIn("result: every answer agreed", combined)
        runs = re.search(r"runs:\n((?:  .*\n)+)", combined).group(1).splitlines()
        self.assertEqual(len(runs), 2)
        self.assertRegex(runs[0], r"^  \d{4}-\d\d-\d\d [\d:]+ UTC, tree \S+, areas left right$")
        self.assertRegex(runs[1], r"^  \d{4}-\d\d-\d\d [\d:]+ UTC, tree \S+, areas right$")
        tree = re.search(r"^tree cross-checked (\S+)$", combined, re.M).group(1)
        self.assertTrue(runs[1].endswith(f"tree {tree}, areas right"))
        # The combined record can itself be combined: nothing changed, nothing runs.
        again = self.tmp / "again"
        again.mkdir()
        shutil.copy(self.folder.parent / "crosscheck-record.txt", again)
        shutil.copy(self.folder / "report.txt", again)
        r = self.run_crosscheck("--combine", str(again / "crosscheck-record.txt"))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("areas none\n", r.stdout)
        self.assertEqual(r.stdout.count(" [run of "), 2)

    def test_a_changed_shared_file_refuses(self):
        record = self.first_run()
        (self.areas / "combine_shared.py").write_text("ONE = 1  # changed\n")
        self.area("right", wrong=False)
        r = self.run_crosscheck("--combine", str(record))
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertIn("what the areas share changed since that run", r.stdout)
        self.assertNotIn("self-test", r.stdout)

    def test_another_seed_or_scale_refuses(self):
        record = self.first_run()
        for flags in (("--seed", "another-seed"), ("--scale", "2"), ("--area", "right")):
            r = self.run_crosscheck("--combine", str(record), *flags)
            self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
            self.assertNotIn("self-test", r.stdout)
        # Without its report beside it, the record cannot be combined.
        (self.earlier / "report.txt").unlink()
        r = self.run_crosscheck("--combine", str(record))
        self.assertEqual(r.returncode, 2)
        self.assertIn("copied aside first", r.stdout)

    def test_an_area_taken_that_did_not_pass_refuses(self):
        record = self.first_run()
        self.area("right", wrong=False)
        # The record says left passed; its report has no line of left's
        # answers agreeing.
        report = self.earlier / "report.txt"
        report.write_text(re.sub(r"^  left: \d+ answers agree.*\n", "", report.read_text(),
                                 flags=re.M))
        r = self.run_crosscheck("--combine", str(record))
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertIn("left passed in the record but its report has no line", r.stdout)
        # An area that failed is run again, never taken: unchanged, it fails again.
        self.area("right", wrong=True)
        shutil.copy(self.folder / "report.txt", report)
        r = self.run_crosscheck("--combine", str(record))
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("areas right\n", r.stdout)
        self.assertIn("right: MISMATCH", r.stdout)


class VersionBump(CombineFixture):
    """A release's version bump rewrites each covered crate's own version
    line: a record made before it still combines. Any other change to a
    covered manifest still refuses. Run in a copy of what the stamp reads,
    so the real tree is not written."""

    def setUp(self):
        super().setUp()
        import stamp
        self.root = self.tmp / "tree"
        real = stamp.ROOT
        files = set(stamp.source_files())
        files |= {real / "Cargo.lock", real / "docs/crypto/actions.toml",
                  real / "tools/lint-standards.toml"}
        files |= {f for f in HERE.rglob("*") if f.is_file() and "__pycache__" not in f.parts}
        for f in files:
            dest = self.root / f.relative_to(real)
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(f, dest)
        self.script = self.root / "tools/crosscheck/crosscheck.py"
        self.manifest = self.root / "core/faraday-keys/Cargo.toml"

    def edit(self, old, new):
        text = self.manifest.read_text()
        self.assertEqual(text.count(old), 1, old)
        self.manifest.write_text(text.replace(old, new))

    def test_a_record_before_a_version_bump_combines(self):
        record = self.first_run()
        self.area("right", wrong=False)
        version = re.search(r'^version = "([^"]*)"$', self.manifest.read_text(), re.M).group(1)
        self.edit(f'version = "{version}"\n', 'version = "99.0.1"\n')
        r = self.run_crosscheck("--combine", str(record))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("taken from it: left\n", r.stdout)

    def test_any_other_change_to_a_covered_manifest_refuses(self):
        record = self.first_run()
        self.edit("faraday-codec = {", "faraday-codec = { features = [],")
        r = self.run_crosscheck("--combine", str(record))
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertIn("what the areas share changed since that run", r.stdout)


DELTA_MODULE = r'''
"""An area that asks Bitcoin Core."""
from common import Area


class Delta(Area):
    name = "delta"
    CORE = True
    LOOPS = (("corpus", 3),)

    def case_corpus(self):
        self.compare("fake.len", {"data": "00"}, lambda: {"n": 1})
'''


class CoreRequired(unittest.TestCase):
    """An area that asks Bitcoin Core does not run without the pinned
    release: the run refuses before the self-test and says what is
    missing and which area needs it."""

    def test_a_run_without_core_refuses_and_names_it(self):
        tmp = pathlib.Path(tempfile.mkdtemp(prefix="crosscheck-test-core-"))
        try:
            (tmp / "fake_delta.py").write_text(DELTA_MODULE)
            (tmp / "schema.json").write_text(FAKE_SCHEMA)
            (tmp / "areas.json").write_text(json.dumps(
                {"delta": ["fake_delta", "Delta", "fake.len", 1]}))
            rust = tmp / "stand-in"
            rust.write_text(STAND_IN)
            rust.chmod(0o755)
            empty = tmp / "no-core"
            empty.mkdir()
            env = dict(os.environ, FARADAY_BITCOIN_CORE=str(empty))
            r = subprocess.run([sys.executable, "-I", "-B", str(HERE / "crosscheck.py"),
                                "--rust", str(rust), "--test-areas", str(tmp), "--allow-network",
                                "--progress", ""], capture_output=True, text=True, timeout=120,
                               env=env)
            self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
            self.assertIn("Bitcoin Core 31.1 is missing", r.stdout)
            self.assertIn("fetch_core.py", r.stdout)
            self.assertIn("(needed by delta)", r.stdout)
            self.assertNotIn("self-test", r.stdout)
        finally:
            shutil.rmtree(tmp)


class RunScript(unittest.TestCase):
    """run.sh itself, with its builds, the areas and the OVMF run replaced."""

    def setUp(self):
        made = tempfile.TemporaryDirectory()
        self.addCleanup(made.cleanup)
        self.root = pathlib.Path(made.name)
        self.script = self.root / "tools/crosscheck/run.sh"
        self.script.parent.mkdir(parents=True)
        shutil.copy(HERE / "run.sh", self.script)
        for name in ("judges.py", "soft.py"):
            (self.script.parent / name).write_text("")
        (self.root / "tools").mkdir(parents=True, exist_ok=True)
        stubs = self.root / "stubs"
        stubs.mkdir()
        self.stub(stubs / "go", "#!/bin/sh\nexit 0\n")
        # Core Lightning's answer program (cc over libsodium) and its offer decoder.
        self.stub(stubs / "cc", "#!/bin/sh\nexit 0\n")
        self.stub(stubs / "pkg-config", "#!/bin/sh\nexit 0\n")
        self.stub(self.script.parent / "build_bolt12_cli.sh", "#!/bin/sh\nexit 0\n")
        self.stub(stubs / "unshare", "#!/bin/sh\n"
                  'while case "$1" in --*) true ;; *) false ;; esac; do shift; done\nexec "$@"\n')
        self.stub(stubs / "cargo", "#!/bin/sh\n"
                  'if [ -n "$CARGO_TARGET_DIR" ]; then\n'
                  '    mkdir -p "$CARGO_TARGET_DIR/debug"\n'
                  "    for b in rust-codex32-answers volvelle-cells; do\n"
                  '        : > "$CARGO_TARGET_DIR/debug/$b"\n'
                  "    done\n"
                  "fi\n"
                  """echo '{"reason":"compiler-artifact","executable":"/stub","""
                  """"target":{"name":"faraday-crosscheck"}}'\n""")
        self.env = dict(os.environ, PATH=f"{stubs}:{os.environ['PATH']}", STUB_DIR=str(self.root))
        self.record = self.root / "out/crosscheck-record.txt"

    @staticmethod
    def stub(path, body):
        path.write_text(body)
        path.chmod(0o755)

    def sides(self, areas, ovmf):
        head = "import os, pathlib, subprocess, sys, time\nroot = pathlib.Path(os.environ['STUB_DIR'])\n"
        (self.script.parent / "crosscheck.py").write_text(head + areas)
        (self.root / "tools/sb-ovmf-check.py").write_text(head + ovmf)

    def test_both_sides_failing_names_both_and_fails_the_run(self):
        self.sides("print('beta: MISMATCH')\n(root / 'areas-ended').touch()\nsys.exit(1)\n",
                   "while not (root / 'areas-ended').exists():\n    time.sleep(0.02)\nsys.exit(1)\n")
        r = subprocess.run([str(self.script)], env=self.env, capture_output=True, text=True, timeout=60)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("beta: MISMATCH", r.stdout)
        self.assertIn("FAILED: the OVMF Secure Boot run", r.stderr)

    def test_a_failed_ovmf_run_leaves_no_record_of_agreement(self):
        self.sides("(root / 'out/crosscheck-record.txt').write_text('result: every answer agreed\\n')\n"
                   "(root / 'areas-ended').touch()\n",
                   "while not (root / 'areas-ended').exists():\n    time.sleep(0.02)\nsys.exit(1)\n")
        r = subprocess.run([str(self.script)], env=self.env, capture_output=True, text=True, timeout=60)
        self.assertNotEqual(r.returncode, 0)
        self.assertNotIn("every answer agreed", self.record.read_text())

    def test_a_signal_ends_the_areas_the_ovmf_run_and_its_qemu(self):
        self.sides("(root / 'areas.pid').write_text(str(os.getpid()))\ntime.sleep(300)\n",
                   "qemu = subprocess.Popen(['sleep', '300'])\n"
                   "(root / 'qemu.pid').write_text(str(qemu.pid))\n"
                   "(root / 'ovmf.pid').write_text(str(os.getpid()))\ntime.sleep(300)\n")
        run = subprocess.Popen([str(self.script)], env=self.env,
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.addCleanup(run.kill)
        files = [self.root / f"{n}.pid" for n in ("areas", "ovmf", "qemu")]
        deadline = time.monotonic() + 60
        while not all(f.exists() and f.read_text() for f in files):
            self.assertLess(time.monotonic(), deadline, "the two sides did not start")
            time.sleep(0.02)
        pids = [int(f.read_text()) for f in files]
        run.terminate()
        self.assertEqual(run.wait(timeout=30), 143)
        deadline = time.monotonic() + 10
        while any(self.alive(p) for p in pids):
            self.assertLess(time.monotonic(), deadline, "something run.sh started is still running")
            time.sleep(0.02)

    @staticmethod
    def alive(pid):
        try:
            state = pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0]
        except OSError:
            return False
        return state != "Z"


if __name__ == "__main__":
    unittest.main()
