"use strict";

const os = require("node:os");
const path = require("node:path");
const vscode = require("vscode");
const {
  LanguageClient,
  State,
  TransportKind,
} = require("vscode-languageclient/node");
const {
  ensureBundledServerExecutable,
  resolveServerCommand,
} = require("./server-path");
const { statusPresentation } = require("./accessibility");

let client;
let outputChannel;
let statusItem;
let stateSubscription;
let restartPromise = Promise.resolve();
let currentStatus = statusPresentation("stopped");

function currentWorkspaceFolder() {
  const editorUri = vscode.window.activeTextEditor?.document.uri;
  const folder = editorUri
    ? vscode.workspace.getWorkspaceFolder(editorUri)
    : vscode.workspace.workspaceFolders?.[0];
  return folder?.uri.fsPath;
}

function serverConfiguration(context) {
  const configuration = vscode.workspace.getConfiguration("neume.server");
  const resolved = resolveServerCommand({
    configuredPath: configuration.get("path", ""),
    extensionPath: context.extensionPath,
    workspaceFolder: currentWorkspaceFolder(),
    homeDirectory: os.homedir(),
  });
  ensureBundledServerExecutable(resolved);
  const environment = configuration.get("environment", {});
  const args = configuration.get("arguments", []);
  return {
    command: resolved.command,
    args: Array.isArray(args) ? args.map(String) : [],
    source: resolved.source,
    options: {
      cwd: currentWorkspaceFolder(),
      env: { ...process.env, ...environment },
    },
  };
}

function setStatus(state, detail) {
  currentStatus = statusPresentation(state, detail);
  statusItem.text = currentStatus.text;
  statusItem.tooltip = currentStatus.tooltip;
  statusItem.accessibilityInformation = currentStatus.accessibilityInformation;
  statusItem.show();
}

async function startClient(context) {
  const server = serverConfiguration(context);
  outputChannel.appendLine(
    `Starting ${server.command} (${server.source} language server)`,
  );
  const serverOptions = {
    command: server.command,
    args: server.args,
    options: server.options,
    transport: TransportKind.stdio,
  };
  const clientOptions = {
    documentSelector: [
      { scheme: "file", language: "neume" },
      { scheme: "untitled", language: "neume" },
    ],
    outputChannel,
    synchronize: {
      configurationSection: ["neume.server", "neume.trace.server"],
    },
  };
  client = new LanguageClient(
    "neume",
    "Neume Language Server",
    serverOptions,
    clientOptions,
  );
  stateSubscription = client.onDidChangeState(({ newState }) => {
    if (newState === State.Running) {
      setStatus("running", `Executable: ${server.command}`);
    } else if (newState === State.Starting) {
      setStatus("starting");
    } else {
      setStatus("stopped");
    }
  });
  setStatus("starting");
  await client.start();
}

async function stopClient() {
  const runningClient = client;
  client = undefined;
  stateSubscription?.dispose();
  stateSubscription = undefined;
  if (runningClient) {
    await runningClient.stop();
  }
}

function restartClient(context) {
  restartPromise = restartPromise
    .then(async () => {
      await stopClient();
      await startClient(context);
    })
    .catch((error) => {
      setStatus("failed");
      outputChannel.appendLine(String(error?.stack || error));
      vscode.window.showErrorMessage(
        `Neume language server could not start: ${error.message || error}`,
        "Open Settings",
        "Show Output",
      ).then((choice) => {
        if (choice === "Open Settings") {
          vscode.commands.executeCommand(
            "workbench.action.openSettings",
            "neume.server",
          );
        } else if (choice === "Show Output") {
          outputChannel.show(true);
        }
      });
    });
  return restartPromise;
}

async function showPackageHelp() {
  if (!client || !client.isRunning()) {
    void vscode.window.showWarningMessage(
      "The Neume language server is not running.",
    );
    return;
  }
  const packageId = await vscode.window.showInputBox({
    title: "Neume package help",
    prompt: "Enter a package ID or leave empty to list every installed package",
    placeHolder: "org.neume.tonal.western",
  });
  if (packageId === undefined) {
    return;
  }
  const params = packageId.trim() ? { package: packageId.trim() } : {};
  try {
    const result = await client.sendRequest("neume/packageHelp", params);
    const document = await vscode.workspace.openTextDocument({
      language: "json",
      content: `${JSON.stringify(result, null, 2)}\n`,
    });
    await vscode.window.showTextDocument(document, { preview: true });
  } catch (error) {
    outputChannel.appendLine(String(error?.stack || error));
    void vscode.window.showErrorMessage(
      `Neume package help failed: ${error.message || error}`,
    );
  }
}

function describeLanguageServerStatus() {
  return vscode.window.showInformationMessage(currentStatus.tooltip);
}

async function activate(context) {
  outputChannel = vscode.window.createOutputChannel("Neume", { log: true });
  statusItem = vscode.window.createStatusBarItem(
    vscode.StatusBarAlignment.Left,
    50,
  );
  statusItem.name = "Neume language server status";
  statusItem.command = "neume.showServerOutput";
  context.subscriptions.push(outputChannel, statusItem);
  context.subscriptions.push(
    vscode.commands.registerCommand("neume.restartLanguageServer", () =>
      restartClient(context),
    ),
    vscode.commands.registerCommand("neume.showServerOutput", () =>
      outputChannel.show(true),
    ),
    vscode.commands.registerCommand("neume.packageHelp", showPackageHelp),
    vscode.commands.registerCommand(
      "neume.describeLanguageServerStatus",
      describeLanguageServerStatus,
    ),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (
        event.affectsConfiguration("neume.server") ||
        event.affectsConfiguration("neume.trace.server")
      ) {
        void restartClient(context);
      }
    }),
  );
  await restartClient(context);
}

async function deactivate() {
  await stopClient();
}

module.exports = { activate, deactivate };
