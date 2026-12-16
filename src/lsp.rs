use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::{
  DidSaveTextDocumentParams, InitializeParams, InitializeResult, MessageType, SaveOptions,
  ServerCapabilities, TextDocumentSyncCapability, TextDocumentSyncOptions,
  TextDocumentSyncSaveOptions, Url,
};
use tower_lsp::{Client, LanguageServer, LspService, Server};

use crate::cmd_line_flags::CMD_FLAGS;
use crate::error_handling::{ArduintErr, ErrorKind, ErrorReporter};

struct Backend {
  client: Client,
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
  async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
    Ok(InitializeResult {
      capabilities: ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Options(
          TextDocumentSyncOptions {
            save: Some(TextDocumentSyncSaveOptions::SaveOptions(SaveOptions {
              include_text: Some(false),
            })),
            ..TextDocumentSyncOptions::default()
          },
        )),
        ..ServerCapabilities::default()
      },
      server_info: None,
    })
  }

  async fn shutdown(&self) -> Result<()> {
    Ok(())
  }

  async fn did_save(&self, params: DidSaveTextDocumentParams) {
    let uri = params.text_document.uri;
    let errors = match read_saved_source(&uri) {
      Ok(source) => {
        let output = crate::process_source(&source);
        if CMD_FLAGS.get().is_some_and(|flags| flags.debug_scanner) {
          for token in &output.tokens {
            self
              .client
              .log_message(MessageType::INFO, format!("[scanner] {}", token.print()))
              .await;
          }
        }
        output.errors
      }
      Err(error) => vec![error],
    };

    report_errors(self.client.clone(), uri, errors).await;
  }
}

fn read_saved_source(uri: &Url) -> std::result::Result<String, ArduintErr> {
  let path = uri.to_file_path().map_err(|_| {
    ArduintErr::new(
      ErrorKind::Cli,
      format!("Cannot read non-file document URI: {uri}"),
      None,
    )
  })?;

  std::fs::read_to_string(&path).map_err(|error| {
    ArduintErr::new(
      ErrorKind::Cli,
      format!("Could not read '{}': {error}", path.display()),
      None,
    )
  })
}

pub async fn report_errors(client: Client, uri: Url, errors: Vec<ArduintErr>) {
  ErrorReporter::LanguageServer { client, uri }
    .report(errors)
    .await;
}

/// Only initializes Tokio and LSP stdin/stdout when explicitly called
pub fn start_lsp() {
  let rt = tokio::runtime::Builder::new_current_thread()
    .build()
    .expect("Failed to start async runtime for LSP");

  rt.block_on(async {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, socket) = LspService::new(|client| Backend { client });
    Server::new(stdin, stdout, socket).serve(service).await;
  });
}
