import SwiftUI

/// User-defined card: checklist / counter / number / text, resetting daily, weekly or monthly.
struct TrackerCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let tracker: Tracker
    @State private var editing = false

    var body: some View {
        let key = DateKey.periodKey(tracker.period, model.day)
        let e = tracker.entries[key] ?? TrackerEntry()
        Card(title: tracker.name, icon: icon, trailing: {
            HStack(spacing: 8) {
                Text(summary(e))
                Button { editing = true } label: { Image(systemName: "slider.horizontal.3") }
                    .buttonStyle(.plain).help("Edit card")
            }
        }) {
            switch tracker.kind {
            case .checklist:
                if tracker.items.isEmpty {
                    Text("No items yet — edit the card to add some.").font(Fonts.body(12)).foregroundStyle(t.muted)
                }
                ForEach(Array(tracker.items.enumerated()), id: \.offset) { i, item in
                    let on = e.checks.contains(i)
                    HStack(spacing: 10) {
                        CheckCircle(done: on) {
                            entry(key) { en in if on { en.checks.removeAll { $0 == i } } else { en.checks.append(i) } }
                        }
                        Text(item).font(Fonts.body(13, .medium)).strikethrough(on, color: t.muted).foregroundStyle(on ? t.muted : t.text)
                        Spacer()
                    }
                    .padding(.vertical, 2)
                }
            case .counter:
                HStack {
                    BigNumber(value: fmt(e.value), unit: tracker.goal.map { "/\(fmt($0)) \(tracker.unit)" } ?? tracker.unit)
                    Spacer()
                    RoundIconButton(icon: "minus", label: "Decrease") { entry(key) { $0.value = max(0, $0.value - 1) } }
                    RoundIconButton(icon: "plus", filled: true, label: "Increase") { entry(key) { $0.value += 1 } }
                }
                if let g = tracker.goal, g > 0 { Bar(progress: e.value / g) }
            case .number:
                HStack(alignment: .firstTextBaseline) {
                    TextField("0", value: Binding(get: { e.value }, set: { v in entry(key) { $0.value = v } }), format: .number)
                        .textFieldStyle(.plain).font(Fonts.display(40)).frame(maxWidth: 160)
                    Text(tracker.unit).font(Fonts.label(13)).foregroundStyle(t.muted)
                    Spacer()
                }
                if let g = tracker.goal, g > 0 { Bar(progress: e.value / g) }
            case .text:
                InlineField(placeholder: "Write something…", value: e.text) { v in entry(key) { $0.text = v } }
                    .padding(10)
                    .background(RoundedRectangle(cornerRadius: 10).fill(t.faint))
            }
        }
        .sheet(isPresented: $editing) { TrackerEditor(tracker: tracker) }
    }

    var icon: String {
        switch tracker.kind { case .checklist: "checklist"; case .counter: "plusminus"; case .number: "number"; case .text: "text.quote" }
    }

    func summary(_ e: TrackerEntry) -> String {
        let period = ["day": "today", "week": "this week", "month": "this month"][tracker.period.rawValue] ?? ""
        switch tracker.kind {
        case .checklist: return "\(e.checks.filter { $0 < tracker.items.count }.count)/\(tracker.items.count) \(period)"
        default: return period
        }
    }

    func fmt(_ v: Double) -> String { v.truncatingRemainder(dividingBy: 1) == 0 ? String(Int(v)) : String(format: "%.1f", v) }

    func entry(_ key: String, _ change: (inout TrackerEntry) -> Void) {
        model.update(\.trackers, tracker.id) { tr in
            var en = tr.entries[key] ?? TrackerEntry()
            change(&en)
            tr.entries[key] = en
        }
    }
}

struct TrackerEditor: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State var tracker: Tracker
    @State private var newItem = ""

    var isNew: Bool { !model.data.trackers.contains { $0.id == tracker.id } }

    var body: some View {
        EditorSheet(title: isNew ? "New card" : "Edit card", onSave: save,
                    onDelete: isNew ? nil : { model.delete(\.trackers, tracker.id); dismiss() }) {
            TextField("Name", text: $tracker.name, prompt: Text("e.g. Weekly chores"))
            Picker("Type", selection: $tracker.kind) {
                Text("Checklist").tag(TrackerKind.checklist)
                Text("Counter").tag(TrackerKind.counter)
                Text("Number").tag(TrackerKind.number)
                Text("Text").tag(TrackerKind.text)
            }
            Picker("Resets", selection: $tracker.period) {
                Text("Every day").tag(TrackerPeriod.day)
                Text("Every week").tag(TrackerPeriod.week)
                Text("Every month").tag(TrackerPeriod.month)
            }
            if tracker.kind == .checklist {
                Section("Items") {
                    ForEach(Array(tracker.items.enumerated()), id: \.offset) { i, _ in
                        HStack {
                            TextField("Item", text: Binding(get: { i < tracker.items.count ? tracker.items[i] : "" },
                                                            set: { if i < tracker.items.count { tracker.items[i] = $0 } }))
                            Button { tracker.items.remove(at: i) } label: { Image(systemName: "minus.circle") }.buttonStyle(.plain)
                        }
                    }
                    HStack {
                        TextField("Add item", text: $newItem).onSubmit(addItem)
                        Button("Add", action: addItem).disabled(newItem.trimmingCharacters(in: .whitespaces).isEmpty)
                    }
                }
            }
            if tracker.kind == .counter || tracker.kind == .number {
                TextField("Goal (optional)", value: $tracker.goal, format: .number)
                TextField("Unit (optional)", text: $tracker.unit, prompt: Text("e.g. km, cups"))
            }
        }
    }

    func addItem() {
        let v = newItem.trimmingCharacters(in: .whitespaces)
        guard !v.isEmpty else { return }
        tracker.items.append(v); newItem = ""
    }

    func save() {
        addItem()
        if tracker.name.trimmingCharacters(in: .whitespaces).isEmpty { tracker.name = "My card" }
        if isNew {
            tracker.updatedAt = nowMs()
            model.add(\.trackers, tracker)
        } else {
            let t = tracker
            model.update(\.trackers, t.id) { $0 = t }
        }
        dismiss()
    }
}

/// Edit a plan item (title, date, time, duration, repeat).
struct ItemEditor: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State var item: PlanItem
    @State private var date = Date()
    @State private var hasTime = false
    @State private var time = Date()
    @State private var multiDay = false
    @State private var until = Date()

    var body: some View {
        EditorSheet(title: "Plan item", onSave: save, onDelete: { model.delete(\.items, item.id); dismiss() }) {
            TextField("Title", text: $item.title)
            DatePicker(item.repeatDays.isEmpty ? "Date" : "Starts", selection: $date, displayedComponents: .date)
            Toggle("At a time", isOn: $hasTime)
            if hasTime { DatePicker("Time", selection: $time, displayedComponents: .hourAndMinute) }
            Stepper(value: Binding(get: { item.duration ?? 0 }, set: { item.duration = $0 > 0 ? $0 : nil }), in: 0...720, step: 15) {
                LabeledContent("Duration", value: item.duration.map(DateKey.durationLabel) ?? "None")
            }
            Toggle(item.repeatDays.isEmpty ? "Lasts more than one day" : "Stops repeating", isOn: $multiDay)
            if multiDay { DatePicker("Until", selection: $until, in: date..., displayedComponents: .date) }
            WeekdayPicker(days: $item.repeatDays, label: "Repeats on")
            AlarmPicker(alarm: $item.alarm, hasTime: hasTime)
        }
        .onAppear {
            date = item.date.flatMap(DateKey.date) ?? Date()
            multiDay = item.endDate != nil
            until = item.endDate.flatMap(DateKey.date) ?? date
            hasTime = item.time != nil
            time = DateKey.cal.date(bySettingHour: (item.time ?? 540) / 60, minute: (item.time ?? 540) % 60, second: 0, of: Date()) ?? Date()
        }
    }

    func save() {
        var it = item
        it.date = DateKey.key(date)
        it.time = hasTime ? DateKey.minutesNow(time) : nil
        let end = DateKey.key(until)
        it.endDate = multiDay && end > (it.date ?? "") ? end : nil
        if it.title.trimmingCharacters(in: .whitespaces).isEmpty { it.title = "Untitled" }
        model.update(\.items, it.id) { $0 = it }
        dismiss()
    }
}

/// Alarm choice for a plan item: off, at the start, or some minutes before (no time → rings at 9:00).
struct AlarmPicker: View {
    @Binding var alarm: Int?
    var hasTime: Bool
    static let choices: [(String, Int?)] = [("Off", nil), ("At the start", 0), ("5 min before", 5), ("10 min before", 10),
                                            ("15 min before", 15), ("30 min before", 30), ("1 hour before", 60), ("1 day before", 1440)]
    var body: some View {
        Picker(selection: $alarm) {
            ForEach(Self.choices, id: \.0) { c in Text(c.0).tag(c.1) }
        } label: {
            Label(hasTime || alarm == nil ? "Alarm" : "Alarm (rings at 9am)", systemImage: alarm == nil ? "bell.slash" : "bell.fill")
        }
    }
}
