//! A local, dependency-free stand-in for the part of TheGrid's semantic model that a
//! batch solution needs. Names and shapes mirror `rust/grid-sdk` so that a System written
//! here moves to TheGrid by changing its imports, not its logic:
//!
//! | here                              | TheGrid (`rust/grid-sdk`)                          |
//! |-----------------------------------|----------------------------------------------------|
//! | `Behavior::handle`                | `Behavior::handle(&mut self, &Inbox, &mut Effects)` |
//! | `Inbox { seq, payload, port }`    | `Inbox { seq: Seq, payload, port: u32 }`           |
//! | `Effects::emit(port, payload)`    | `Effects::emit(cap_slot: u32, payload: Vec<u8>)`   |
//! | `Runner::couple(source, listener)`| a coupling a System creates from its source cap    |
//!
//! The rules here are the ones TheGrid enforces, so a solution that passes here does not
//! depend on anything this runner does for it:
//! - a System changes only inside `handle`; nothing reaches into another System's state;
//! - an outbound port has exactly one writer (the System that owns it) and any number of
//!   listeners, so each coupling has one agreed order;
//! - deliveries are processed in the order they were emitted;
//! - an outbound port that no coupling leaves is the boundary: its emissions go to the host.

use std::collections::{HashMap, VecDeque};

pub type SystemId = usize;
pub type Port = u32;

/// One message arriving at an inbound port. `seq` is the position in the coupling it came
/// through; `port` is the inbound port it landed on.
pub struct Inbox<'a> {
    pub seq: u64,
    pub payload: &'a [u8],
    pub port: Port,
}

/// The described effects of one step. A System can only emit on its own outbound ports.
#[derive(Default)]
pub struct Effects {
    emits: Vec<(Port, Vec<u8>)>,
}

impl Effects {
    pub fn emit(&mut self, port: Port, payload: Vec<u8>) {
        self.emits.push((port, payload));
    }
}

/// A System's behavior: one step, `(message, state) -> (new state, effects)`.
/// State is the implementor's own fields, mutated in place.
pub trait Behavior {
    fn handle(&mut self, inbox: &Inbox, out: &mut Effects);
}

/// A message that left the Grid through an outbound port no coupling listens to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emission {
    pub source: SystemId,
    pub port: Port,
    pub payload: Vec<u8>,
}

struct Coupling {
    listeners: Vec<(SystemId, Port)>,
    next_seq: u64,
}

struct Delivery {
    target: SystemId,
    port: Port,
    seq: u64,
    payload: Vec<u8>,
}

#[derive(Default)]
pub struct Runner {
    systems: Vec<Box<dyn Behavior>>,
    couplings: HashMap<(SystemId, Port), Coupling>,
    queue: VecDeque<Delivery>,
    external: Vec<Emission>,
}

impl Runner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, system: impl Behavior + 'static) -> SystemId {
        self.systems.push(Box::new(system));
        self.systems.len() - 1
    }

    /// Attach `listener` to the outbound port `source`. The source System is the only writer
    /// of the coupling this creates or extends.
    pub fn couple(&mut self, source: (SystemId, Port), listener: (SystemId, Port)) {
        self.couplings
            .entry(source)
            .or_insert_with(|| Coupling {
                listeners: Vec::new(),
                next_seq: 0,
            })
            .listeners
            .push(listener);
    }

    /// The host boundary: a message from outside the Grid, delivered to an inbound port.
    pub fn deliver(&mut self, target: SystemId, port: Port, payload: Vec<u8>) {
        self.queue.push_back(Delivery {
            target,
            port,
            seq: 0,
            payload,
        });
    }

    /// Run steps until no message is in flight.
    pub fn run(&mut self) {
        while let Some(delivery) = self.queue.pop_front() {
            let mut out = Effects::default();
            let inbox = Inbox {
                seq: delivery.seq,
                payload: &delivery.payload,
                port: delivery.port,
            };
            self.systems[delivery.target].handle(&inbox, &mut out);
            for (port, payload) in out.emits {
                self.route(delivery.target, port, payload);
            }
        }
    }

    /// Emissions on outbound ports no System listens to, in emission order.
    pub fn take_external(&mut self) -> Vec<Emission> {
        std::mem::take(&mut self.external)
    }

    fn route(&mut self, source: SystemId, port: Port, payload: Vec<u8>) {
        match self.couplings.get_mut(&(source, port)) {
            None => self.external.push(Emission {
                source,
                port,
                payload,
            }),
            Some(coupling) => {
                let seq = coupling.next_seq;
                coupling.next_seq += 1;
                for &(target, in_port) in &coupling.listeners {
                    self.queue.push_back(Delivery {
                        target,
                        port: in_port,
                        seq,
                        payload: payload.clone(),
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Forwards every payload on its outbound port 0.
    struct Relay;
    impl Behavior for Relay {
        fn handle(&mut self, inbox: &Inbox, out: &mut Effects) {
            out.emit(0, inbox.payload.to_vec());
        }
    }

    /// Reports `[tag, seq, payload...]` on an outbound port nothing listens to.
    struct Tag(u8);
    impl Behavior for Tag {
        fn handle(&mut self, inbox: &Inbox, out: &mut Effects) {
            let mut report = vec![self.0, inbox.seq as u8];
            report.extend_from_slice(inbox.payload);
            out.emit(0, report);
        }
    }

    #[test]
    fn one_source_fans_out_in_order_and_unwired_ports_reach_the_host() {
        let mut grid = Runner::new();
        let relay = grid.add(Relay);
        let a = grid.add(Tag(b'a'));
        let b = grid.add(Tag(b'b'));
        grid.couple((relay, 0), (a, 0));
        grid.couple((relay, 0), (b, 0));
        grid.deliver(relay, 0, b"x".to_vec());
        grid.deliver(relay, 0, b"y".to_vec());

        grid.run();

        let got: Vec<Vec<u8>> = grid
            .take_external()
            .into_iter()
            .map(|e| e.payload)
            .collect();
        assert_eq!(
            got,
            vec![
                b"a\x00x".to_vec(),
                b"b\x00x".to_vec(),
                b"a\x01y".to_vec(),
                b"b\x01y".to_vec()
            ],
        );
    }
}
