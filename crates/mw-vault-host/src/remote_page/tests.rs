use super::*;

#[test]
fn every_window_survives_the_wire() {
    let card = RemoteCard {
        inputs: vec![("plank".into(), 2)],
        outputs: vec![("stick".into(), 4)],
        ..RemoteCard::default()
    };
    let fluid_card = RemoteCard {
        inputs: (0..10).map(|i| (format!("item_{i}"), 1)).collect(),
        outputs: vec![("stick".into(), 2)],
        fluid_inputs: vec![("water".into(), 1000)],
        fluid_outputs: vec![("steam".into(), 500)],
    };
    let group = RemoteProvider {
        pos: [-1, 2, -3],
        block: "base:vault_assembler".into(),
        cards: vec![Some(card), Some(fluid_card), None],
    };
    for page in [
        RemotePage::Drive(vec![None]),
        RemotePage::Encoder { blanks: 3 },
        RemotePage::Signal {
            item: "dirt".into(),
            target: 64,
            level: 7,
        },
        RemotePage::Providers(vec![group]),
        RemotePage::Cabinet(RemoteCabinet {
            slots: vec![vec![Some("rack_server".into()), None], Vec::new()],
            units: 8,
            order_slots: 4,
            power: 19,
        }),
    ] {
        let mut w = Writer::new();
        page.write(&mut w);
        let bytes = w.finish();
        let mut r = Reader::new(&bytes);
        assert_eq!(RemotePage::read(&mut r), Ok(page));
        assert!(r.is_empty());
    }
}
