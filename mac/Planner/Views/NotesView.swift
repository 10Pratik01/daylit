import SwiftUI

struct NotesView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var selected: String?
    @State private var search = ""
    #if os(iOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    private var phone: Bool { sizeClass == .compact }
    #else
    private let phone = false
    #endif

    var body: some View {
        let notes = model.data.liveNotes
            .filter { search.isEmpty || $0.title.localizedCaseInsensitiveContains(search) || $0.body.localizedCaseInsensitiveContains(search) }
            .sorted { ($0.pinned ? 1 : 0, $0.updatedAt) > ($1.pinned ? 1 : 0, $1.updatedAt) }
        HStack(alignment: .top, spacing: 14) {
            // a phone shows either the list or the open note
            if !phone || selected == nil {
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text("NOTES").font(Fonts.label(11)).tracking(1.6)
                    Spacer()
                    RoundIconButton(icon: "plus", filled: true, size: 26, label: "New note") { newNote() }
                        .keyboardShortcut("n", modifiers: .command)
                }
                TextField("", text: $search, prompt: Text("Search notes").foregroundStyle(t.muted))
                    .textFieldStyle(.plain).font(Fonts.body(12))
                    .padding(.horizontal, 12).padding(.vertical, 9)
                    .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(t.faint))
                    .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(t.stroke))
                ScrollView {
                    VStack(spacing: 6) {
                        ForEach(notes) { n in
                            Button { selected = n.id } label: {
                                VStack(alignment: .leading, spacing: 3) {
                                    HStack(spacing: 6) {
                                        if n.pinned { Image(systemName: "pin.fill").font(.system(size: 9)).foregroundStyle(t.accent) }
                                        Text(n.title.isEmpty ? "Untitled" : n.title).font(Fonts.body(13, .semibold)).lineLimit(1)
                                    }
                                    Text(n.body.isEmpty ? "No text" : n.body).font(Fonts.body(11)).foregroundStyle(t.muted).lineLimit(2)
                                    Text(Date(timeIntervalSince1970: Double(n.updatedAt) / 1000), format: .relative(presentation: .named))
                                        .font(Fonts.label(9)).foregroundStyle(t.muted.opacity(0.8))
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(10)
                                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(selected == n.id ? t.accent.opacity(0.18) : t.faint))
                                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(selected == n.id ? t.accent.opacity(0.5) : .clear))
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            .contextMenu {
                                Button(n.pinned ? "Unpin" : "Pin") { model.update(\.notes, n.id) { $0.pinned.toggle() } }
                                Button("Delete", role: .destructive) { model.delete(\.notes, n.id); if selected == n.id { selected = nil } }
                            }
                        }
                    }
                }
                .scrollIndicators(.never)
            }
            .padding(16)
            .frame(width: phone ? nil : 300)
            .frame(maxWidth: phone ? .infinity : nil, maxHeight: .infinity, alignment: .top)
            .background(CardBackground())
            }

            if !phone || selected != nil {
            Group {
                if phone, selected != nil {
                    Button { selected = nil } label: { Label("Notes", systemImage: "chevron.left").font(Fonts.body(14, .semibold)) }
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                if let id = selected ?? notes.first?.id, let note = model.data.liveNotes.first(where: { $0.id == id }) {
                    NoteEditor(note: note).id(note.id)
                } else {
                    VStack(spacing: 12) {
                        Image(systemName: "doc.text").font(.system(size: 34)).foregroundStyle(t.muted)
                        Text("No notes yet").font(Fonts.body(15, .semibold))
                        AccentButton(title: "New note", icon: "plus") { newNote() }
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .padding(phone ? 14 : 22)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(CardBackground())
            }
        }
        .padding(.horizontal, phone ? 10 : 22).padding(.bottom, phone ? 10 : 22)
    }

    func newNote() {
        let n = Note()
        model.add(\.notes, n)
        selected = n.id
    }
}

struct NoteEditor: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let note: Note
    @State private var bodyText = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                InlineField(placeholder: "Title", value: note.title, font: Fonts.display(38)) { v in
                    model.update(\.notes, note.id) { $0.title = v }
                }
                Button { model.update(\.notes, note.id) { $0.pinned.toggle() } } label: {
                    Image(systemName: note.pinned ? "pin.fill" : "pin").foregroundStyle(note.pinned ? t.accent : t.muted)
                }
                .buttonStyle(.plain).help(note.pinned ? "Unpin" : "Pin")
                Button { model.delete(\.notes, note.id) } label: { Image(systemName: "trash").foregroundStyle(t.muted) }
                    .buttonStyle(.plain).help("Delete note")
            }
            Text(Date(timeIntervalSince1970: Double(note.createdAt) / 1000), format: .dateTime.weekday(.wide).month().day().year())
                .font(Fonts.label(10)).foregroundStyle(t.muted)
            TextEditor(text: $bodyText)
                .font(Fonts.body(14, .regular))
                .scrollContentBackground(.hidden)
                .lineSpacing(4)
                .onAppear { bodyText = note.body }
                .onChange(of: bodyText) { _, v in if v != note.body { model.update(\.notes, note.id) { $0.body = v } } }
        }
    }
}
