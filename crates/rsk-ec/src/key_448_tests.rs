// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 RS-Key contributors
// Public fixtures from RFC 8032 §7.4 and RFC 7748 §6.2.
use super::tests::hex_bytes;
use super::*;

const A: [u8; 56] = [
    0x9a, 0x8f, 0x49, 0x25, 0xd1, 0x51, 0x9f, 0x57, 0x75, 0xcf, 0x46, 0xb0, 0x4b, 0x58, 0x00, 0xd4,
    0xee, 0x9e, 0xe8, 0xba, 0xe8, 0xbc, 0x55, 0x65, 0xd4, 0x98, 0xc2, 0x8d, 0xd9, 0xc9, 0xba, 0xf5,
    0x74, 0xa9, 0x41, 0x97, 0x44, 0x89, 0x73, 0x91, 0x00, 0x63, 0x82, 0xa6, 0xf1, 0x27, 0xab, 0x1d,
    0x9a, 0xc2, 0xd8, 0xc0, 0xa5, 0x98, 0x72, 0x6b,
];
const AP: [u8; 56] = [
    0x9b, 0x08, 0xf7, 0xcc, 0x31, 0xb7, 0xe3, 0xe6, 0x7d, 0x22, 0xd5, 0xae, 0xa1, 0x21, 0x07, 0x4a,
    0x27, 0x3b, 0xd2, 0xb8, 0x3d, 0xe0, 0x9c, 0x63, 0xfa, 0xa7, 0x3d, 0x2c, 0x22, 0xc5, 0xd9, 0xbb,
    0xc8, 0x36, 0x64, 0x72, 0x41, 0xd9, 0x53, 0xd4, 0x0c, 0x5b, 0x12, 0xda, 0x88, 0x12, 0x0d, 0x53,
    0x17, 0x7f, 0x80, 0xe5, 0x32, 0xc4, 0x1f, 0xa0,
];
const B: [u8; 56] = [
    0x1c, 0x30, 0x6a, 0x7a, 0xc2, 0xa0, 0xe2, 0xe0, 0x99, 0x0b, 0x29, 0x44, 0x70, 0xcb, 0xa3, 0x39,
    0xe6, 0x45, 0x37, 0x72, 0xb0, 0x75, 0x81, 0x1d, 0x8f, 0xad, 0x0d, 0x1d, 0x69, 0x27, 0xc1, 0x20,
    0xbb, 0x5e, 0xe8, 0x97, 0x2b, 0x0d, 0x3e, 0x21, 0x37, 0x4c, 0x9c, 0x92, 0x1b, 0x09, 0xd1, 0xb0,
    0x36, 0x6f, 0x10, 0xb6, 0x51, 0x73, 0x99, 0x2d,
];
const BP: [u8; 56] = [
    0x3e, 0xb7, 0xa8, 0x29, 0xb0, 0xcd, 0x20, 0xf5, 0xbc, 0xfc, 0x0b, 0x59, 0x9b, 0x6f, 0xec, 0xcf,
    0x6d, 0xa4, 0x62, 0x71, 0x07, 0xbd, 0xb0, 0xd4, 0xf3, 0x45, 0xb4, 0x30, 0x27, 0xd8, 0xb9, 0x72,
    0xfc, 0x3e, 0x34, 0xfb, 0x42, 0x32, 0xa1, 0x3c, 0xa7, 0x06, 0xdc, 0xb5, 0x7a, 0xec, 0x3d, 0xae,
    0x07, 0xbd, 0xc1, 0xc6, 0x7b, 0xf3, 0x36, 0x09,
];
const SH: [u8; 56] = [
    0x07, 0xff, 0xf4, 0x18, 0x1a, 0xc6, 0xcc, 0x95, 0xec, 0x1c, 0x16, 0xa9, 0x4a, 0x0f, 0x74, 0xd1,
    0x2d, 0xa2, 0x32, 0xce, 0x40, 0xa7, 0x75, 0x52, 0x28, 0x1d, 0x28, 0x2b, 0xb6, 0x0c, 0x0b, 0x56,
    0xfd, 0x24, 0x64, 0xc3, 0x35, 0x54, 0x39, 0x36, 0x52, 0x1c, 0x24, 0x40, 0x30, 0x85, 0xd5, 0x9a,
    0x44, 0x9a, 0x50, 0x37, 0x51, 0x4a, 0x87, 0x9d,
];

#[test]
fn ed448_empty_context_matches_rfc8032_and_keeps_output_bounds() {
    for (seed, message, public, signature) in [
        (
            hex_bytes::<57>(concat!(
                "6c82a562cb808d10d632be89c8513ebf6c929f34ddfa8c9f63c9960ef6e348a3",
                "528c8a3fcc2f044e39a3fc5b94492f8f032e7549a20098f95b"
            )),
            &hex_bytes::<0>("")[..],
            hex_bytes::<57>(concat!(
                "5fd7449b59b461fd2ce787ec616ad46a1da1342485a70e1f8a0ea75d80e96778",
                "edf124769b46c7061bd6783df1e50f6cd1fa1abeafe8256180"
            )),
            hex_bytes::<114>(concat!(
                "533a37f6bbe457251f023c0d88f976ae2dfb504a843e34d2074fd823d41a591f",
                "2b233f034f628281f2fd7a22ddd47d7828c59bd0a21bfd3980ff0d2028d4b18a",
                "9df63e006c5d1c2d345b925d8dc00b4104852db99ac5c7cdda8530a113a0f4db",
                "b61149f05a7363268c71d95808ff2e652600"
            )),
        ),
        (
            hex_bytes::<57>(concat!(
                "c4eab05d357007c632f3dbb48489924d552b08fe0c353a0d4a1f00acda2c463a",
                "fbea67c5e8d2877c5e3bc397a659949ef8021e954e0a12274e"
            )),
            &hex_bytes::<1>("03")[..],
            hex_bytes::<57>(concat!(
                "43ba28f430cdff456ae531545f7ecd0ac834a55d9358c0372bfa0c6c6798c086",
                "6aea01eb00742802b8438ea4cb82169c235160627b4c3a9480"
            )),
            hex_bytes::<114>(concat!(
                "26b8f91727bd62897af15e41eb43c377efb9c610d48f2335cb0bd0087810f435",
                "2541b143c4b981b7e18f62de8ccdf633fc1bf037ab7cd779805e0dbcc0aae1cb",
                "cee1afb2e027df36bc04dcecbf154336c19f0af7e0a6472905e799f1953d2a0f",
                "f3348ab21aa4adafd1d234441cf807c03a00"
            )),
        ),
        (
            hex_bytes::<57>(concat!(
                "cd23d24f714274e744343237b93290f511f6425f98e64459ff203e8985083ffd",
                "f60500553abc0e05cd02184bdb89c4ccd67e187951267eb328"
            )),
            &hex_bytes::<11>("0c3e544074ec63b0265e0c")[..],
            hex_bytes::<57>(concat!(
                "dcea9e78f35a1bf3499a831b10b86c90aac01cd84b67a0109b55a36e9328b1e3",
                "65fce161d71ce7131a543ea4cb5f7e9f1d8b00696447001400"
            )),
            hex_bytes::<114>(concat!(
                "1f0a8888ce25e8d458a21130879b840a9089d999aaba039eaf3e3afa090a09d3",
                "89dba82c4ff2ae8ac5cdfb7c55e94d5d961a29fe0109941e00b8dbdeea6d3b05",
                "1068df7254c0cdc129cbe62db2dc957dbb47b51fd3f213fb8698f064774250a5",
                "028961c9bf8ffd973fe5d5c206492b140e00"
            )),
        ),
        (
            hex_bytes::<57>(concat!(
                "258cdd4ada32ed9c9ff54e63756ae582fb8fab2ac721f2c8e676a72768513d93",
                "9f63dddb55609133f29adf86ec9929dccb52c1c5fd2ff7e21b"
            )),
            &hex_bytes::<12>("64a65f3cdedcdd66811e2915")[..],
            hex_bytes::<57>(concat!(
                "3ba16da0c6f2cc1f30187740756f5e798d6bc5fc015d7c63cc9510ee3fd44adc",
                "24d8e968b6e46e6f94d19b945361726bd75e149ef09817f580"
            )),
            hex_bytes::<114>(concat!(
                "7eeeab7c4e50fb799b418ee5e3197ff6bf15d43a14c34389b59dd1a7b1b85b4a",
                "e90438aca634bea45e3a2695f1270f07fdcdf7c62b8efeaf00b45c2c96ba457e",
                "b1a8bf075a3db28e5c24f6b923ed4ad747c3c9e03c7079efb87cb110d3a99861",
                "e72003cbae6d6b8b827e4e6c143064ff3c00"
            )),
        ),
        (
            hex_bytes::<57>(concat!(
                "7ef4e84544236752fbb56b8f31a23a10e42814f5f55ca037cdcc11c64c9a3b29",
                "49c1bb60700314611732a6c2fea98eebc0266a11a93970100e"
            )),
            &hex_bytes::<13>("64a65f3cdedcdd66811e2915e7")[..],
            hex_bytes::<57>(concat!(
                "b3da079b0aa493a5772029f0467baebee5a8112d9d3a22532361da294f7bb381",
                "5c5dc59e176b4d9f381ca0938e13c6c07b174be65dfa578e80"
            )),
            hex_bytes::<114>(concat!(
                "6a12066f55331b6c22acd5d5bfc5d71228fbda80ae8dec26bdd306743c5027cb",
                "4890810c162c027468675ecf645a83176c0d7323a2ccde2d80efe5a1268e8aca",
                "1d6fbc194d3f77c44986eb4ab4177919ad8bec33eb47bbb5fc6e28196fd1caf5",
                "6b4e7e0ba5519234d047155ac727a1053100"
            )),
        ),
        (
            hex_bytes::<57>(concat!(
                "d65df341ad13e008567688baedda8e9dcdc17dc024974ea5b4227b6530e339bf",
                "f21f99e68ca6968f3cca6dfe0fb9f4fab4fa135d5542ea3f01"
            )),
            &hex_bytes::<64>(concat!(
                "bd0f6a3747cd561bdddf4640a332461a4a30a12a434cd0bf40d766d9c6d458e5",
                "512204a30c17d1f50b5079631f64eb3112182da3005835461113718d1a5ef944"
            ))[..],
            hex_bytes::<57>(concat!(
                "df9705f58edbab802c7f8363cfe5560ab1c6132c20a9f1dd163483a26f8ac53a",
                "39d6808bf4a1dfbd261b099bb03b3fb50906cb28bd8a081f00"
            )),
            hex_bytes::<114>(concat!(
                "554bc2480860b49eab8532d2a533b7d578ef473eeb58c98bb2d0e1ce488a98b1",
                "8dfde9b9b90775e67f47d4a1c3482058efc9f40d2ca033a0801b63d45b3b722e",
                "f552bad3b4ccb667da350192b61c508cf7b6b5adadc2c8d9a446ef003fb05cba",
                "5f30e88e36ec2703b349ca229c2670833900"
            )),
        ),
        (
            hex_bytes::<57>(concat!(
                "2ec5fe3c17045abdb136a5e6a913e32ab75ae68b53d2fc149b77e504132d3756",
                "9b7e766ba74a19bd6162343a21c8590aa9cebca9014c636df5"
            )),
            &hex_bytes::<256>(concat!(
                "15777532b0bdd0d1389f636c5f6b9ba734c90af572877e2d272dd078aa1e567c",
                "fa80e12928bb542330e8409f3174504107ecd5efac61ae7504dabe2a602ede89",
                "e5cca6257a7c77e27a702b3ae39fc769fc54f2395ae6a1178cab4738e543072f",
                "c1c177fe71e92e25bf03e4ecb72f47b64d0465aaea4c7fad372536c8ba516a60",
                "39c3c2a39f0e4d832be432dfa9a706a6e5c7e19f397964ca4258002f7c0541b5",
                "90316dbc5622b6b2a6fe7a4abffd96105eca76ea7b98816af0748c10df048ce0",
                "12d901015a51f189f3888145c03650aa23ce894c3bd889e030d565071c59f409",
                "a9981b51878fd6fc110624dcbcde0bf7a69ccce38fabdf86f3bef6044819de11"
            ))[..],
            hex_bytes::<57>(concat!(
                "79756f014dcfe2079f5dd9e718be4171e2ef2486a08f25186f6bff43a9936b9b",
                "fe12402b08ae65798a3d81e22e9ec80e7690862ef3d4ed3a00"
            )),
            hex_bytes::<114>(concat!(
                "c650ddbb0601c19ca11439e1640dd931f43c518ea5bea70d3dcde5f4191fe53f",
                "00cf966546b72bcc7d58be2b9badef28743954e3a44a23f880e8d4f1cfce2d7a",
                "61452d26da05896f0a50da66a239a8a188b6d825b3305ad77b73fbac0836ecc6",
                "0987fd08527c1a8e80d5823e65cafe2a3d00"
            )),
        ),
        (
            hex_bytes::<57>(concat!(
                "872d093780f5d3730df7c212664b37b8a0f24f56810daa8382cd4fa3f77634ec",
                "44dc54f1c2ed9bea86fafb7632d8be199ea165f5ad55dd9ce8"
            )),
            &hex_bytes::<1023>(concat!(
                "6ddf802e1aae4986935f7f981ba3f0351d6273c0a0c22c9c0e8339168e675412",
                "a3debfaf435ed651558007db4384b650fcc07e3b586a27a4f7a00ac8a6fec2cd",
                "86ae4bf1570c41e6a40c931db27b2faa15a8cedd52cff7362c4e6e23daec0fbc",
                "3a79b6806e316efcc7b68119bf46bc76a26067a53f296dafdbdc11c77f7777e9",
                "72660cf4b6a9b369a6665f02e0cc9b6edfad136b4fabe723d2813db3136cfde9",
                "b6d044322fee2947952e031b73ab5c603349b307bdc27bc6cb8b8bbd7bd32321",
                "9b8033a581b59eadebb09b3c4f3d2277d4f0343624acc817804728b25ab79717",
                "2b4c5c21a22f9c7839d64300232eb66e53f31c723fa37fe387c7d3e50bdf9813",
                "a30e5bb12cf4cd930c40cfb4e1fc622592a49588794494d56d24ea4b40c89fc0",
                "596cc9ebb961c8cb10adde976a5d602b1c3f85b9b9a001ed3c6a4d3b1437f520",
                "96cd1956d042a597d561a596ecd3d1735a8d570ea0ec27225a2c4aaff26306d1",
                "526c1af3ca6d9cf5a2c98f47e1c46db9a33234cfd4d81f2c98538a09ebe76998",
                "d0d8fd25997c7d255c6d66ece6fa56f11144950f027795e653008f4bd7ca2dee",
                "85d8e90f3dc315130ce2a00375a318c7c3d97be2c8ce5b6db41a6254ff264fa6",
                "155baee3b0773c0f497c573f19bb4f4240281f0b1f4f7be857a4e59d416c06b4",
                "c50fa09e1810ddc6b1467baeac5a3668d11b6ecaa901440016f389f80acc4db9",
                "77025e7f5924388c7e340a732e554440e76570f8dd71b7d640b3450d1fd5f041",
                "0a18f9a3494f707c717b79b4bf75c98400b096b21653b5d217cf3565c9597456",
                "f70703497a078763829bc01bb1cbc8fa04eadc9a6e3f6699587a9e75c94e5bab",
                "0036e0b2e711392cff0047d0d6b05bd2a588bc109718954259f1d86678a579a3",
                "120f19cfb2963f177aeb70f2d4844826262e51b80271272068ef5b3856fa8535",
                "aa2a88b2d41f2a0e2fda7624c2850272ac4a2f561f8f2f7a318bfd5caf969614",
                "9e4ac824ad3460538fdc25421beec2cc6818162d06bbed0c40a387192349db67",
                "a118bada6cd5ab0140ee273204f628aad1c135f770279a651e24d8c14d75a605",
                "9d76b96a6fd857def5e0b354b27ab937a5815d16b5fae407ff18222c6d1ed263",
                "be68c95f32d908bd895cd76207ae726487567f9a67dad79abec316f683b17f2d",
                "02bf07e0ac8b5bc6162cf94697b3c27cd1fea49b27f23ba2901871962506520c",
                "392da8b6ad0d99f7013fbc06c2c17a569500c8a7696481c1cd33e9b14e40b82e",
                "79a5f5db82571ba97bae3ad3e0479515bb0e2b0f3bfcd1fd33034efc6245eddd",
                "7ee2086ddae2600d8ca73e214e8c2b0bdb2b047c6a464a562ed77b73d2d841c4",
                "b34973551257713b753632efba348169abc90a68f42611a40126d7cb21b58695",
                "568186f7e569d2ff0f9e745d0487dd2eb997cafc5abf9dd102e62ff66cba87"
            ))[..],
            hex_bytes::<57>(concat!(
                "a81b2e8a70a5ac94ffdbcc9badfc3feb0801f258578bb114ad44ece1ec0e799d",
                "a08effb81c5d685c0c56f64eecaef8cdf11cc38737838cf400"
            )),
            hex_bytes::<114>(concat!(
                "e301345a41a39a4d72fff8df69c98075a0cc082b802fc9b2b6bc503f926b65bd",
                "df7f4c8f1cb49f6396afc8a70abe6d8aef0db478d4c6b2970076c6a0484fe76d",
                "76b3a97625d79f1ce240e7c576750d295528286f719b413de9ada3e8eb78ed57",
                "3603ce30d8bb761785dc30dbc320869e1a00"
            )),
        ),
    ] {
        let key = PrivKey::from_scalar(Curve::Ed448, &seed).unwrap();
        assert_eq!(key.curve(), Curve::Ed448);
        assert_eq!(key.scalar(), seed);
        let mut point = [0x55; 58];
        assert_eq!(key.public_point(&mut point), Ok(57));
        assert_eq!(point[..57], public);
        assert_eq!(point[57], 0x55);
        let mut result = [0x55; 115];
        let n = key.sign(message, &mut result).unwrap();
        assert_eq!(n, crate::ED448_SIG_LEN);
        assert_eq!(n, signature.len());
        assert_eq!(result[..114], signature);
        assert_eq!(result[114], 0x55);
        assert_eq!(key.sign(&[4], &mut result), Ok(114));
        assert_ne!(result[..114], signature);
        assert_eq!(key.ecdh(&BP, &mut result), Err(EcError::Unsupported));
        let mut short = [0x55; 113];
        assert_eq!(key.sign(message, &mut short), Err(EcError::Failed));
        assert_eq!(short, [0x55; 113]);
        assert_eq!(key.public_point(&mut short[..56]), Err(EcError::Failed));
        assert_eq!(short, [0x55; 113]);
    }
}

#[test]
fn x448_both_sides_match_rfc7748_and_reject_invalid_inputs_without_writing() {
    for (scalar, public, peer) in [(A, AP, BP), (B, BP, AP)] {
        let key = PrivKey::from_scalar(Curve::X448, &scalar).unwrap();
        assert_eq!(key.curve(), Curve::X448);
        assert_eq!(key.scalar(), scalar);
        let mut point = [0x55; 57];
        assert_eq!(key.public_point(&mut point), Ok(56));
        assert_eq!(point[..56], public);
        assert_eq!(point[56], 0x55);
        let mut out = [0x55; 57];
        assert_eq!(key.ecdh(&peer, &mut out), Ok(56));
        assert_eq!(out[..56], SH);
        assert_eq!(out[56], 0x55);
        out.fill(0x55);
        assert_eq!(key.sign(&[], &mut out), Err(EcError::Unsupported));
        assert_eq!(key.public_point(&mut out[..55]), Err(EcError::Failed));
        assert_eq!(key.ecdh(&peer, &mut out[..55]), Err(EcError::Failed));
        for malformed in [&[][..], &peer[..55], &[0; 57][..]] {
            assert_eq!(key.ecdh(malformed, &mut out), Err(EcError::BadPoint));
        }
        for low in [[0; 56], core::array::from_fn(|i| u8::from(i == 0))] {
            assert_eq!(key.ecdh(&low, &mut out), Err(EcError::RejectedPoint));
        }
        assert_eq!(out, [0x55; 57]);
    }
}

#[test]
fn fixed_width_448_material_is_never_padded_or_truncated() {
    struct Sample;
    impl Rng for Sample {
        fn fill(&mut self, out: &mut [u8]) {
            out.fill(0x5a);
        }
    }
    for (curve, len) in [(Curve::Ed448, 57), (Curve::X448, 56)] {
        for size in 0..=66 {
            assert_eq!(
                PrivKey::from_scalar(curve, &[0x5a; 66][..size]).is_some(),
                size == len
            );
        }
        let generated = PrivKey::generate(curve, &mut Sample).unwrap();
        assert_eq!(generated.curve(), curve);
        assert_eq!(generated.scalar(), &[0x5a; 66][..len]);
    }
}
