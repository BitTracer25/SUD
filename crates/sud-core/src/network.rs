use crate::block::Block;
use crate::transaction::Transaction;
use libp2p::{
    gossipsub::{self, IdentTopic as Topic, MessageAuthenticity, ValidationMode},
    kad::{store::MemoryStore, Behaviour as KadBehaviour, Event as KadEvent},
    mdns, noise,
    request_response::{self, cbor, ProtocolSupport},
    swarm::NetworkBehaviour,
    tcp, yamux, PeerId, StreamProtocol, Swarm, SwarmBuilder,
};
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::time::Duration;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum NetworkMessage {
    NewTransaction(Transaction),
    NewBlock(Block),
    SyncRequest(u64),
    SyncResponse(Vec<Block>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRequest {
    pub from_block_index: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncResponse {
    pub blocks: Vec<Block>,
}

#[derive(Debug)]
pub enum AppEvent {
    Gossipsub(gossipsub::Event),
    Mdns(mdns::Event),
    RequestResponse(request_response::Event<SyncRequest, SyncResponse>),
    Kademlia(KadEvent),
}

impl From<gossipsub::Event> for AppEvent {
    fn from(event: gossipsub::Event) -> Self {
        AppEvent::Gossipsub(event)
    }
}

impl From<mdns::Event> for AppEvent {
    fn from(event: mdns::Event) -> Self {
        AppEvent::Mdns(event)
    }
}

impl From<request_response::Event<SyncRequest, SyncResponse>> for AppEvent {
    fn from(event: request_response::Event<SyncRequest, SyncResponse>) -> Self {
        AppEvent::RequestResponse(event)
    }
}

impl From<KadEvent> for AppEvent {
    fn from(event: KadEvent) -> Self {
        AppEvent::Kademlia(event)
    }
}

#[derive(NetworkBehaviour)]
#[behaviour(to_swarm = "AppEvent")]
pub struct AppBehaviour {
    pub gossipsub: gossipsub::Behaviour,
    pub mdns: mdns::tokio::Behaviour,
    pub req_resp: cbor::Behaviour<SyncRequest, SyncResponse>,
    pub kademlia: KadBehaviour<MemoryStore>,
}

pub struct P2PNode {
    pub swarm: Swarm<AppBehaviour>,
    pub tx_topic: Topic,
    pub block_topic: Topic,
}

impl P2PNode {
    pub async fn new() -> Result<Self, Box<dyn Error>> {
        let tx_topic = Topic::new("quantum-txs");
        let block_topic = Topic::new("quantum-blocks");

        let mut swarm = SwarmBuilder::with_new_identity()
            .with_tokio()
            .with_tcp(
                tcp::Config::default(),
                noise::Config::new,
                yamux::Config::default,
            )?
            .with_behaviour(|key| {
                let message_authenticity = MessageAuthenticity::Signed(key.clone());
                let gossipsub_config = gossipsub::ConfigBuilder::default()
                    .heartbeat_interval(Duration::from_secs(1))
                    .max_transmit_size(crate::params::MAX_MESSAGE_BYTES)
                    .validation_mode(ValidationMode::Permissive)
                    .build()
                    .map_err(|msg| std::io::Error::new(std::io::ErrorKind::Other, msg))?;

                let mut gossipsub = gossipsub::Behaviour::new(message_authenticity, gossipsub_config)?;
                gossipsub.subscribe(&tx_topic)?;
                gossipsub.subscribe(&block_topic)?;

                let mdns = mdns::tokio::Behaviour::new(mdns::Config::default(), key.public().to_peer_id())?;

                let codec = cbor::codec::Codec::default()
                    .set_request_size_maximum(crate::params::MAX_MESSAGE_BYTES as u64)
                    .set_response_size_maximum(crate::params::MAX_MESSAGE_BYTES as u64);
                let req_resp = cbor::Behaviour::with_codec(
                    codec,
                    [(
                        StreamProtocol::new("/quantum-sync/1.0.0"),
                        ProtocolSupport::Full,
                    )],
                    request_response::Config::default(),
                );

                // --- KADEMLIA DHT INITIALIZATION ---
                let local_peer_id = key.public().to_peer_id();
                let store = MemoryStore::new(local_peer_id);
                let mut kademlia = KadBehaviour::new(local_peer_id, store);

                // Optional: Configure static bootstrap nodes here if needed
                let bootstrap_nodes: Vec<(&str, &str)> = vec![
                    // ("192.168.1.100", "24006"), // Example static node IP & port
                ];

                for (ip, port) in bootstrap_nodes {
                    if let Ok(addr) = format!("/ip4/{}/tcp/{}", ip, port).parse::<libp2p::Multiaddr>() {
                        if let Some(peer_id) = addr.iter().find_map(|p| {
                            if let libp2p::multiaddr::Protocol::P2p(id) = p {
                                Some(id)
                            } else {
                                None
                            }
                        }) {
                            kademlia.add_address(&peer_id, addr);
                        }
                    }
                }

                let _ = kademlia.bootstrap();
                // -----------------------------------

                Ok(AppBehaviour {
                    gossipsub,
                    mdns,
                    req_resp,
                    kademlia,
                })
            })?
            .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(60)))
            .build();

        swarm.listen_on("/ip4/0.0.0.0/tcp/51234".parse()?)?;

        Ok(Self {
            swarm,
            tx_topic,
            block_topic,
        })
    }

    pub fn send_sync_request(&mut self, peer_id: &PeerId, from_block_index: usize) {
        let request = SyncRequest { from_block_index };
        self.swarm
            .behaviour_mut()
            .req_resp
            .send_request(peer_id, request);
    }

    pub fn broadcast_transaction(&mut self, tx: &Transaction) -> Result<(), Box<dyn Error>> {
        let msg = NetworkMessage::NewTransaction(tx.clone());
        let encoded = bincode::serialize(&msg)?;
        self.swarm
            .behaviour_mut()
            .gossipsub
            .publish(self.tx_topic.clone(), encoded)?;
        Ok(())
    }

    pub fn broadcast_block(&mut self, block: &Block) -> Result<(), Box<dyn Error>> {
        let msg = NetworkMessage::NewBlock(block.clone());
        let encoded = bincode::serialize(&msg)?;
        self.swarm
            .behaviour_mut()
            .gossipsub
            .publish(self.block_topic.clone(), encoded)?;
        Ok(())
    }

    pub fn broadcast_raw(&mut self, msg: NetworkMessage) {
        let active_topic = self.swarm.behaviour().gossipsub.topics().next().cloned();

        if let Some(topic) = active_topic {
            if let Ok(data) = bincode::serialize(&msg) {
                let _ = self.swarm.behaviour_mut().gossipsub.publish(topic, data);
            }
        }
    }
}