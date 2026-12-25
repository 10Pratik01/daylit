import SwiftUI

/// Projects (SPEC): progress bar, current task, click a task to move it todo → doing → done. Claude can manage these too.
struct ProjectsCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        let ps = model.data.liveProjects
        Card(title: "Projects", icon: "square.stack.3d.up.fill", trailing: { Text(ps.isEmpty ? "track progress" : "\(ps.count) active") }) {
            if ps.isEmpty {
                Text("Add a project below, or ask Claude in Me → Claude.").font(Fonts.body(11)).foregroundStyle(t.muted)
            }
            ForEach(ps) { p in
                let g = p.progress
                VStack(alignment: .leading, spacing: 6) {
                    HStack { Text(p.name).font(Fonts.body(13, .semibold)); Spacer(); Text("\(g.done)/\(g.total)").font(Fonts.label(10)).foregroundStyle(t.muted) }
                    ProgressView(value: Double(g.done), total: Double(max(1, g.total))).tint(t.accent)
                    if let c = p.current { (Text("Now: ").foregroundStyle(t.muted) + Text(c.title)).font(Fonts.body(11)) }
                    FlowTasks(project: p)
                    EntryField(placeholder: "Add a task") { v in
                        model.update(\.projects, p.id) { $0.tasks.append(ProjectTask(title: v)) }
                    }
                }
                .padding(.vertical, 4)
            }
            EntryField(placeholder: "New project name") { v in model.add(\.projects, Project(name: v)) }
        }
    }
}

private struct FlowTasks: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let project: Project
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            ForEach(project.tasks) { task in
                Button {
                    model.update(\.projects, project.id) { p in
                        guard let i = p.tasks.firstIndex(where: { $0.id == task.id }) else { return }
                        let next = ["todo": "doing", "doing": "done", "done": "todo"][p.tasks[i].status] ?? "todo"
                        if next == "doing" { for j in p.tasks.indices where p.tasks[j].status == "doing" { p.tasks[j].status = "todo" } }
                        p.tasks[i].status = next
                    }
                } label: {
                    HStack(spacing: 7) {
                        Image(systemName: task.status == "done" ? "checkmark.circle.fill" : task.status == "doing" ? "circle.inset.filled" : "circle")
                            .foregroundStyle(task.status == "todo" ? t.muted : t.accent)
                        Text(task.title).strikethrough(task.status == "done").foregroundStyle(task.status == "done" ? t.muted : t.text)
                    }
                    .font(Fonts.body(12))
                }
                .buttonStyle(.plain).help("Click: todo → doing → done")
            }
        }
    }
}

/// Me → Assistant: paste your own Gemini (free) or Claude key once (stored encrypted on the hub), then chat. Changes sync everywhere.
struct AssistantSection: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var status: AssistantStatus?
    @State private var models: [AIModel] = []
    @State private var provider = "gemini"
    @State private var key = ""
    @State private var input = ""
    @State private var history: [(role: String, text: String)] = []
    @State private var busy = false
    @State private var error = ""

    private var who: String { AIProvider.name(status?.provider) }

    var body: some View {
        Card(title: status?.hasKey == true ? who : "Assistant", icon: "sparkles") {
            if model.device.username.isEmpty {
                Text("Sign in (Account & sync) to talk to your own AI here.").font(Fonts.body(11)).foregroundStyle(t.muted)
            } else if let s = status, !s.enabled {
                Text("The assistant is turned off on this hub.").font(Fonts.body(11)).foregroundStyle(t.muted)
            } else if let s = status, !s.hasKey {
                Text("Your own AI can create projects, add and update tasks, and put things on your calendar.")
                    .font(Fonts.body(11)).foregroundStyle(t.muted)
                Picker("Provider", selection: $provider) { Text("Gemini (free)").tag("gemini"); Text("Claude").tag("anthropic") }
                    .pickerStyle(.segmented).labelsHidden()
                Text(provider == "gemini"
                     ? "Create a free key at aistudio.google.com → Get API key. Free keys have daily limits; Flash models are the free ones."
                     : "Paste a Claude API key from console.anthropic.com → API keys (billed to your Claude account).")
                    .font(Fonts.body(11)).foregroundStyle(t.muted)
                SecureField("API key", text: $key, prompt: Text(provider == "gemini" ? "AIza…" : "sk-ant-…")).textFieldStyle(.roundedBorder)
                AccentButton(title: busy ? "Checking…" : "Save key", icon: "key.fill") {
                    run { let r = try await model.sync.saveAssistantKey(key, provider: provider); key = ""; status = r.status; models = r.models }
                }
                .disabled(busy || key.isEmpty)
                Text("The key is checked, then stored encrypted and used only for your chats.").font(Fonts.body(10)).foregroundStyle(t.muted)
            } else if let s = status {
                if s.provider == "gemini" && !models.isEmpty {
                    Picker("Model", selection: Binding(get: { s.model ?? "" }, set: { id in
                        run { try await model.sync.setAssistantModel(id); status?.model = id }
                    })) { ForEach(models) { Text($0.label).tag($0.id) } }
                    .font(Fonts.body(11))
                } else {
                    Text(s.provider == "gemini" ? (s.model ?? "") : "Claude Opus 5.6").font(Fonts.body(10)).foregroundStyle(t.muted)
                }
                ScrollView {
                    VStack(alignment: .leading, spacing: 8) {
                        if history.isEmpty { Text("Ask about your day, or tell \(who) what to set up.").font(Fonts.body(11)).foregroundStyle(t.muted) }
                        ForEach(Array(history.enumerated()), id: \.offset) { _, m in
                            Text(m.text).font(Fonts.body(12)).textSelection(.enabled)
                                .padding(8).background(RoundedRectangle(cornerRadius: 10).fill(m.role == "user" ? t.accent.opacity(0.2) : t.faint))
                                .frame(maxWidth: .infinity, alignment: m.role == "user" ? .trailing : .leading)
                        }
                        if busy { ProgressView().controlSize(.small) }
                    }
                }
                .frame(minHeight: 120, maxHeight: 260)
                TextField("Message \(who)", text: $input, prompt: Text("Create a project “Website launch” with 4 tasks"), axis: .vertical)
                    .textFieldStyle(.roundedBorder).lineLimit(1...4).disabled(busy)
                    .onSubmit(send)
                HStack {
                    AccentButton(title: "Send", icon: "paperplane.fill", action: send).disabled(busy || input.trimmingCharacters(in: .whitespaces).isEmpty)
                    Spacer()
                    Button("Remove key") { run { try await model.sync.saveAssistantKey(nil); history = []; models = []; status = AssistantStatus(enabled: true, hasKey: false) } }
                        .buttonStyle(.plain).font(Fonts.body(11)).foregroundStyle(t.muted)
                }
            } else {
                ProgressView().controlSize(.small)
            }
            if !error.isEmpty { Text(error).font(Fonts.body(11)).foregroundStyle(.red) }
        }
        .task(id: model.device.username) {
            guard !model.device.username.isEmpty else { return }
            do {
                let s = try await model.sync.assistantStatus(); status = s
                if s.hasKey && s.provider == "gemini" { models = try await model.sync.assistantModels() }
            } catch { self.error = error.localizedDescription }
        }
    }

    func send() {
        let text = input.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty, !busy else { return }
        input = ""; history.append(("user", text))
        run { history.append(("assistant", try await model.sync.ask(history))) } onError: { history.removeLast() }
    }

    func run(_ work: @escaping () async throws -> Void, onError: @escaping () -> Void = {}) {
        busy = true; error = ""
        Task { defer { busy = false }; do { try await work() } catch { onError(); self.error = error.localizedDescription } }
    }
}
