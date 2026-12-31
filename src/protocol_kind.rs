//! What a request is called in the log.

use super::Request;

impl Request {
    /// Its name alone, for logs: a payload can be large or hold paths.
    pub fn kind(&self) -> &'static str {
        match self {
            Request::Hello { .. } => "Hello",
            Request::PairCommit { .. } => "PairCommit",
            Request::PairReveal { .. } => "PairReveal",
            Request::PairFinal { .. } => "PairFinal",
            Request::Status => "Status",
            Request::Relay { .. } => "Relay",
            Request::Park => "Park",
            Request::CompareProject { .. } => "CompareProject",
            Request::TransferStatus { .. } => "TransferStatus",
            Request::ApproveFiles { .. } => "ApproveFiles",
            Request::ProjectInfo { .. } => "ProjectInfo",
            Request::Manifest { .. } => "Manifest",
            Request::Hashes { .. } => "Hashes",
            Request::CountFiles { .. } => "CountFiles",
            Request::GetFile { .. } => "GetFile",
            Request::ReadFile { .. } => "ReadFile",
            Request::ReadStill { .. } => "ReadStill",
            Request::BeginPush { .. } => "BeginPush",
            Request::PutFile { .. } => "PutFile",
            Request::MakeDir { .. } => "MakeDir",
            Request::SetMtime { .. } => "SetMtime",
            Request::MakeSymlink { .. } => "MakeSymlink",
            Request::Remove { .. } => "Remove",
            Request::EndPush => "EndPush",
            Request::EndPull { .. } => "EndPull",
            Request::ExchangeCommands { .. } => "ExchangeCommands",
            Request::SyncProject { .. } => "SyncProject",
            Request::SetFolderPath { .. } => "SetFolderPath",
            Request::RunRemote { .. } => "RunRemote",
            Request::CommandGroups { .. } => "CommandGroups",
            Request::Propose { .. } => "Propose",
            Request::RunEvents { .. } => "RunEvents",
            Request::Continuous { .. } => "Continuous",
            Request::EndContinuous { .. } => "EndContinuous",
            Request::Scratchpad(_) => "Scratchpad",
            Request::ScratchpadFiles { .. } => "ScratchpadFiles",
            Request::Notify(_) => "Notify",
            Request::ProposalState { .. } => "ProposalState",
            Request::WithdrawProposal { .. } => "WithdrawProposal",
        }
    }
}
