# AgentDesk
## A Unified Desktop Workspace for AI Coding Agents

**Product Requirements & Technical Architecture**

Version: 1.0  
Status: Initial Specification

---

# 1. Overview

AgentDesk is a cross-platform desktop application designed to manage, orchestrate, and interact with multiple AI coding agents through a unified graphical interface.

The application provides a modern alternative to terminal-based agent managers such as Herder, with a fully featured GUI, native project management, session management, Git integration, remote machine support, and a multilingual interface.

The core philosophy is simple:

**Do not reinvent AI coding agents. Use their native CLI tools, SDKs, and officially supported interfaces as execution engines, and build a unified user experience around them.**

AgentDesk should support multiple agent ecosystems, including:

- Claude Code
- OpenCode
- OpenAI Codex CLI
- Grok / xAI tools
- Gemini CLI
- Other compatible coding agents
- OpenAI-compatible API endpoints
- Custom CLI-based agents

The application should remain provider-agnostic and extensible.

# 2. Core Principles

## 2.1. Native Agent Execution

Whenever possible, AgentDesk must use the official CLI or SDK provided by each agent.

Examples:

- Claude Code runs through its official CLI.
- OpenCode runs through its CLI or official SDK.
- Codex runs through its official CLI.
- Other agents use their native execution interfaces when available.

AgentDesk must not reimplement their internal agent loops, tool execution engines, authentication mechanisms, or context management systems.

## 2.2. Unified User Experience

Although each agent has its own execution engine and capabilities, users should interact with them through a consistent interface.

The UI should provide unified concepts for:

- Projects
- Sessions
- Messages
- Agent status
- Tool executions
- Permission requests
- File changes
- Git operations
- Execution logs

Provider-specific capabilities should remain accessible without compromising the unified experience.

## 2.3. Provider Independence

Users must be able to switch between different agents and providers without restructuring their projects.

A project should not be permanently tied to a specific provider.

Each session can use a different agent, model, or provider configuration.

## 2.4. Local-First Architecture

AgentDesk should primarily run locally.

Project files, session metadata, configurations, and application state should remain on the user's machine unless remote execution or external integrations explicitly require otherwise.

## 2.5. Extensibility

The architecture must allow new agent adapters and providers to be added without modifying the core application.

# 3. Technology Stack

| Component | Technology |
|---|---|
| Desktop Framework | Tauri 2 |
| Backend | Rust |
| Frontend | Vue 3 |
| Language | TypeScript |
| UI Framework | Tailwind CSS |
| UI Components | shadcn-vue |
| State Management | Pinia |
| Database | SQLite |
| Terminal Integration | PTY |
| Code Editor / Diff | Monaco Editor or CodeMirror |
| Communication | Tauri Events / IPC |
| Remote Execution | SSH |

The application should support Linux, Windows, and macOS.

Linux should be a first-class development and testing platform.

# 4. Application Architecture

AgentDesk consists of five major layers.

## 4.1. Desktop UI

The Vue frontend provides the complete graphical experience.

Responsibilities:

- Project navigation
- Session management
- Chat interface
- Agent status visualization
- File explorer
- Git interface
- Diff viewer
- Terminal access
- Permission approval interface
- Provider configuration
- Application settings

The UI must be independent of individual agent implementations.

## 4.2. Core Backend

The Rust backend manages application functionality.

Responsibilities:

- Project lifecycle
- Session lifecycle
- Agent process management
- Adapter registration
- Configuration management
- Database operations
- Event routing
- Process monitoring
- Permission handling
- Remote machine management

## 4.3. Agent Adapter Layer

Every supported agent must have its own adapter.

Initial adapter structure:

```text
AgentManager
├── ClaudeCodeAdapter
├── OpenCodeAdapter
├── CodexAdapter
├── GeminiCLIAdapter
├── XAIAdapter
├── OpenAICompatibleAdapter
└── CustomCLIAdapter
```

Adapters translate between the unified application interface and the native interface of each agent.

An adapter should implement capabilities such as:

- Detect installation
- Detect version
- Check authentication status
- Start a session
- Resume a session
- Send user input
- Receive streaming output
- Stop execution
- Handle permissions
- Report execution status
- Retrieve session information
- Expose provider-specific features

Not every adapter needs to implement every capability.

The architecture must support capability discovery so the UI can display only features supported by the selected agent.

## 4.4. Execution Layer

AgentDesk must support multiple execution strategies.

### Strategy A: Native CLI

Execute the official CLI as a child process.

Examples:

- Claude Code CLI
- Codex CLI
- Gemini CLI

Use official non-interactive or structured output modes when available.

### Strategy B: Official SDK

Use an official SDK or supported programmatic interface when available.

Example:

- OpenCode SDK

This approach can provide structured messages, events, tool execution information, and session management.

### Strategy C: PTY

Use a pseudo-terminal for agents that require interactive terminal sessions or do not provide a suitable structured interface.

PTY should also be available as an optional terminal view for advanced users.

### Strategy D: OpenAI-Compatible API

Provide a native API adapter for OpenAI-compatible endpoints.

Users should be able to configure:

- Base URL
- API Key
- Model ID
- Custom HTTP headers
- Request timeout
- Optional provider metadata

The adapter should support streaming responses and common OpenAI-compatible chat completion interfaces.

Provider-specific extensions should be optional.

## 4.5. Storage Layer

SQLite should store:

- Projects
- Sessions
- Messages
- Agent configurations
- Provider configurations
- Remote machine definitions
- Session metadata
- Application preferences
- Recent activity

Large logs and temporary execution data should be managed separately when appropriate.

Secrets must not be stored as plain text in SQLite. Use the operating system's secure credential storage.

# 5. Project Management

Projects are the primary organizational unit.

A project represents a local or remote development workspace.

Each project should contain:

- Name
- Description
- Repository path
- Git information
- Preferred agent
- Preferred model
- Project-specific instructions
- Environment configuration
- Associated sessions
- Worktree information

## 5.1. Multiple Projects

Users must be able to manage multiple independent projects.

Each project can have multiple concurrent sessions.

Example:

```text
Projects
├── ERP System
│   ├── Session: Backend Refactoring
│   ├── Session: Frontend Development
│   └── Session: Bug Investigation
│
├── Mobile Application
│   ├── Session: UI Development
│   └── Session: API Integration
│
└── Internal Tools
    └── Session: Documentation
```

## 5.2. Project Instructions

Support project-level instruction files.

The application should be able to detect and preserve existing instruction files used by different agents.

Do not automatically overwrite provider-specific instruction files.

# 6. Session Management

Sessions represent individual agent conversations and execution contexts.

Each session belongs to a project.

A session should contain:

- Agent
- Provider
- Model
- Working directory
- Session identifier
- Execution state
- Message history
- Created timestamp
- Last activity timestamp
- Associated Git worktree (optional)

## 6.1. Concurrent Sessions

Users must be able to run multiple sessions simultaneously.

Each session should operate independently.

The application must support:

- Start
- Pause when supported
- Resume
- Stop
- Archive
- Delete
- Duplicate configuration
- Restore previous sessions when supported by the underlying agent

The application must not assume that every agent supports identical session lifecycle operations.

## 6.2. Session Status

Possible states:

- Initializing
- Idle
- Running
- Waiting for Input
- Waiting for Approval
- Completed
- Failed
- Stopped

Status transitions must be managed by the backend and reflected in the UI.

# 7. Unified Chat Interface

The primary interaction model should be a modern chat interface rather than a terminal.

Requirements:

- Streaming responses
- Markdown rendering
- Code highlighting
- Copy message
- Retry where supported
- Edit and resubmit messages where supported
- Message timestamps
- Tool execution indicators
- File change summaries
- Error presentation
- Context and execution information when available

The interface must correctly handle:

- Persian
- Arabic
- English
- Mixed RTL and LTR content
- Code blocks
- File paths
- URLs
- Inline code

Text rendering must be independent of terminal rendering.

A dedicated bidi-aware message renderer should handle mixed-direction text.

# 8. Tool Execution and Approval Management

AgentDesk must provide a unified way to inspect tool executions and permission requests.

Examples:

- File read
- File write
- File modification
- Shell command execution
- Git operations
- External network access
- MCP tool execution

The UI should display:

- Tool name
- Input parameters when available
- Execution status
- Output
- Errors
- Duration
- Approval requirements

## 8.1. Permission Requests

When an agent requests user approval, AgentDesk should display a graphical approval interface.

Available actions may include:

- Approve
- Reject
- Approve for this session, if supported
- Open detailed information

The underlying agent must remain responsible for enforcing its own permissions.

AgentDesk must not silently bypass permission mechanisms.

# 9. Git Integration

Git should be a first-class feature.

Features:

- Repository detection
- Current branch
- Working tree status
- Changed files
- Diff viewer
- Staging and unstaging
- Commit creation
- Branch creation
- Branch switching
- Commit history
- Worktree management

## 9.1. Git Worktrees

Support Git worktrees to allow multiple agents to work on the same repository without directly modifying the same working directory.

Example:

```text
ERP Repository
├── main
├── worktree/backend-refactor
├── worktree/frontend-ui
└── worktree/bug-fix
```

Users should be able to create a session in a new worktree or attach it to an existing one.

Worktree creation must be explicit and transparent.

# 10. File Management

Provide a built-in project file explorer.

Features:

- Directory navigation
- File preview
- File search
- File creation
- File deletion
- File renaming
- Open in external editor
- Changed file indicators
- Diff integration

The application should not attempt to replace a full IDE.

It should provide enough file management functionality to make common coding workflows possible without leaving the application.

# 11. Terminal Integration

A terminal should be available as an optional panel.

Its primary purpose is to provide direct access to the project environment and native CLI processes.

Requirements:

- Multiple terminal tabs
- Independent PTY sessions
- Shell selection
- Working directory selection
- Copy and paste
- Search
- Font configuration
- ANSI color support

The terminal is not the primary interaction interface for AI agents.

Where possible, structured agent events should be rendered through native UI components rather than displaying raw terminal output.

# 12. Provider and Model Management

Provide a central provider management interface.

## 12.1. Provider Categories

### Native CLI Agents

- Anthropic Claude Code
- OpenCode
- OpenAI Codex
- Google Gemini CLI
- Other supported CLI tools

### API Providers

- OpenAI
- Anthropic API
- xAI / Grok
- Google Gemini API
- OpenRouter
- Custom OpenAI-compatible services

The application should distinguish between an agent runtime and an API provider.

For example, OpenCode is an agent runtime that can use multiple providers.

Claude Code is a native agent runtime with its own supported authentication and provider configuration mechanisms.

## 12.2. Provider Configuration

Each provider configuration may include:

- Display name
- Provider type
- Authentication method
- API endpoint
- API key reference
- Default model
- Custom headers
- Timeout settings
- Additional provider-specific options

API keys must be stored securely.

## 12.3. Model Management

Users should be able to:

- Add models
- Edit models
- Remove models
- Set default models
- Associate models with providers
- Configure model-specific parameters where supported

Model lists should not be assumed to be identical across providers.

# 13. Remote Machines

AgentDesk should support remote execution through SSH.

Users should be able to register remote machines.

Each machine should contain:

- Name
- Host
- Port
- Username
- Authentication method
- Default working directory
- Available agents
- Connection status

Remote execution should allow users to run native agent CLIs on remote machines while controlling them through the local UI.

The remote execution layer should be designed independently of the local execution layer.

Future support may include multiple machines and remote session recovery.

# 14. Multilingual and RTL Support

Multilingual support is a core requirement.

Initial languages:

- English
- Persian

The application must support:

- Full RTL layout
- Correct mixed-direction text
- Persian date formatting (optional)
- Localized application messages
- Configurable fonts
- Correct code and path rendering
- Language switching without restarting

The chat renderer must handle mixed Persian and English content correctly.

The application must not rely on terminal bidi capabilities for its primary UI.

# 15. User Interface Structure

Suggested application layout:

```text
┌─────────────────────────────────────────────────────────────┐
│ AgentDesk                                     Settings      │
├───────────────┬─────────────────────────────┬───────────────┤
│               │                             │               │
│ Projects      │       Session Workspace     │  Inspector    │
│               │                             │               │
│ ERP System    │  Agent: Claude Code         │  Changed      │
│  ├─ Backend   │                             │  Files        │
│  ├─ Frontend  │  Chat Messages              │               │
│               │                             │  Tool Calls   │
│ Mobile App    │  Agent Activity             │               │
│               │                             │  Git Status   │
│ Tools         │                             │               │
│               │                             │               │
├───────────────┴─────────────────────────────┴───────────────┤
│ Terminal / Logs / Diff / Files                              │
└─────────────────────────────────────────────────────────────┘
```

## Main Navigation

- Dashboard
- Projects
- Sessions
- Machines
- Providers
- Settings

## Session Workspace Tabs

- Chat
- Changes
- Files
- Terminal
- Logs
- Git

The layout should be customizable where practical.

# 16. Security and Compliance

Security must be considered a core architectural requirement.

## 16.1. Authentication

AgentDesk must use the authentication methods officially supported by each agent and provider.

For native CLI agents:

- Authentication should be performed through the official CLI login flow.
- AgentDesk must not extract, copy, or independently reuse subscription OAuth tokens.
- AgentDesk must not impersonate official clients.
- AgentDesk must not modify authentication flows to bypass provider restrictions.

For API providers:

- Use supported API keys and authentication mechanisms.
- Store secrets in operating system credential storage.
- Never expose API keys to the frontend unnecessarily.

## 16.2. Subscription Compliance

The application must not:

- Convert subscription credentials into a generic API gateway.
- Share subscription credentials between users.
- Rotate accounts to circumvent provider usage limits.
- Circumvent rate limits or subscription restrictions.
- Misrepresent third-party usage as official first-party application usage.

Using an official CLI does not automatically make every integration or redistribution scenario compliant.

Provider-specific terms must be respected.

## 16.3. Process Isolation

Each agent session should run in an independently managed process.

The backend should:

- Track child processes
- Handle graceful termination
- Clean up abandoned processes
- Prevent accidental cross-project execution
- Restrict access to sensitive application data

## 16.4. Command Execution Safety

AgentDesk must distinguish between:

- Commands executed by an agent
- Commands executed directly by the user
- Commands requiring additional approval

Security decisions should be delegated to the native agent whenever possible.

# 17. Database Design

Initial entities:

```text
projects
sessions
messages
agents
agent_versions
agent_configurations
providers
provider_models
machines
worktrees
terminal_sessions
execution_events
permission_requests
application_settings
```

The database schema should be designed to support future migrations and additional agent capabilities.

Provider credentials must not be stored directly in ordinary database records.

Session history should preserve the original agent and provider identifiers.

# 18. Development Roadmap

## Phase 1: Foundation

- Tauri application
- Vue frontend
- Rust backend
- SQLite integration
- Application navigation
- Project management
- Agent adapter architecture

## Phase 2: Initial Agent Support

- Claude Code CLI adapter
- OpenCode integration
- Codex CLI adapter
- Process management
- Session management
- Streaming messages
- Basic error handling

## Phase 3: Unified Workspace

- Chat interface
- Tool execution visualization
- Permission handling
- File explorer
- Diff viewer
- Terminal panel
- Multiple concurrent sessions

## Phase 4: Provider Management

- OpenAI-compatible API adapter
- Anthropic API
- OpenAI API
- xAI / Grok
- Gemini
- Custom provider configurations
- Model management

## Phase 5: Git Integration

- Repository management
- Diff viewer improvements
- Branch management
- Worktree integration
- Commit management

## Phase 6: Advanced Features

- Remote machines
- SSH execution
- Session recovery
- Advanced monitoring
- Usage and token statistics where available
- Extensible custom agent adapters

# 19. MVP Scope

The initial MVP should focus on a small but complete workflow.

Required features:

1. Native desktop application.
2. Project management.
3. Multiple sessions per project.
4. Claude Code CLI integration.
5. OpenCode integration.
6. Codex CLI integration.
7. Unified graphical chat interface.
8. Streaming responses.
9. Process lifecycle management.
10. Tool execution visualization.
11. Permission approval interface.
12. Basic Git integration.
13. File explorer and diff viewer.
14. Optional terminal panel.
15. Persian and English support.

Remote execution, advanced provider management, and extensive customization can follow after the MVP.

# 20. Non-Goals

AgentDesk is not intended to:

- Build a new AI coding agent.
- Replace existing agent execution engines.
- Replace VS Code or other full IDEs.
- Reimplement provider authentication.
- Build an API proxy for subscription credentials.
- Circumvent provider limits.
- Force all agents to expose identical internal functionality.

The goal is to provide a unified management and interaction layer.

# 21. Acceptance Criteria

The initial release should satisfy the following conditions:

- Users can create and manage multiple projects.
- Users can run multiple independent agent sessions.
- Each agent runs through its supported native execution interface.
- Users can communicate with agents without using a terminal.
- Responses stream correctly into the graphical interface.
- Persian and mixed RTL/LTR messages render correctly.
- Agent-specific tool calls and permission requests are visible.
- Users can inspect file changes.
- Git operations are available.
- Agent processes are managed reliably.
- Provider-specific functionality is preserved where necessary.
- Adding another agent does not require redesigning the core application.
- API keys and other secrets are securely managed.

# 22. Final Product Vision

AgentDesk should become a unified desktop workspace for the modern AI-assisted software development workflow.

Instead of switching between multiple terminal windows, different agent applications, and provider-specific interfaces, developers should be able to manage their entire AI development environment from one place.

The application should combine:

- The flexibility of native coding agents.
- The simplicity of a modern graphical interface.
- The organizational capabilities of project management tools.
- The visibility of Git and development tools.
- The extensibility of an adapter-based architecture.
- The independence of a local-first desktop application.

**One workspace. Multiple agents. Multiple providers. One consistent experience.**

The underlying agents remain independent. AgentDesk simply makes working with them significantly easier.