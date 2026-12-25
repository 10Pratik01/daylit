import SwiftUI

struct BigNumber: View {
    @Environment(\.theme) private var t
    let value: String
    var unit: String = ""
    var size: CGFloat = 48
    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 3) {
            Text(value).font(Fonts.display(size)).contentTransition(.numericText())
            if !unit.isEmpty { Text(unit).font(Fonts.label(13)).foregroundStyle(t.muted) }
        }
    }
}

// MARK: Water

struct WaterCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        let k = model.today, goal = max(1, model.data.prefs.waterGoal)
        let n = model.data.day(k).water
        Card(title: "Water", icon: "drop.fill", trailing: { Text("goal \(goal)") }) {
            HStack(alignment: .bottom, spacing: 14) {
                Button { set(n + 1) } label: { Glass(fill: Double(n) / Double(goal)) }
                    .buttonStyle(.plain).accessibilityLabel("Add a glass")
                VStack(alignment: .leading, spacing: 8) {
                    BigNumber(value: "\(n)", unit: "/\(goal)")
                    HStack(spacing: 3) {
                        ForEach(0..<min(goal, 12), id: \.self) { i in
                            Circle().fill(i < n ? t.accent : t.text.opacity(0.15)).frame(width: 7, height: 7)
                        }
                    }
                    HStack(spacing: 8) {
                        RoundIconButton(icon: "minus", label: "Remove a glass") { set(n - 1) }
                        RoundIconButton(icon: "plus", filled: true, label: "Add a glass") { set(n + 1) }
                    }
                }
            }
        }
    }
    func set(_ v: Int) { model.updateDay(model.today) { $0.water = max(0, min(40, v)) } }
}

struct Glass: View {
    @Environment(\.theme) private var t
    var fill: Double
    var body: some View {
        let shape = UnevenRoundedRectangle(topLeadingRadius: 4, bottomLeadingRadius: 12, bottomTrailingRadius: 12, topTrailingRadius: 4)
        ZStack(alignment: .bottom) {
            shape.fill(t.text.opacity(0.06))
            shape.fill(LinearGradient(colors: [t.accent.opacity(0.65), t.accent], startPoint: .top, endPoint: .bottom))
                .frame(height: 96 * min(1, max(0, fill)))
                .animation(.spring(duration: 0.5), value: fill)
        }
        .frame(width: 58, height: 96)
        .clipShape(shape)
        .overlay(shape.stroke(t.text.opacity(0.3), lineWidth: 1.5))
    }
}

// MARK: Sleep

struct SleepCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        let k = model.today, d = model.data
        let v = d.day(k).sleep
        let week = (0..<7).map { DateKey.add($0 - 6, to: k) }          // the past seven nights, oldest first
        let avg = d.sleepAverage(endingOn: k), before = d.sleepAverage(endingOn: DateKey.add(-7, to: k))
        Card(title: "Sleep", icon: "moon.fill", trailing: {
            Text(avg.map { a in String(format: "week avg %.1fh", a) + (before.map { String(format: " · before %.1fh", $0) } ?? "") } ?? "last night")
        }) {
            HStack(alignment: .center) {
                BigNumber(value: v.map { $0.truncatingRemainder(dividingBy: 1) == 0 ? String(Int($0)) : String(format: "%.1f", $0) } ?? "–", unit: "h")
                Spacer()
                RoundIconButton(icon: "minus", label: "Less sleep") { set((v ?? d.prefs.sleepGoal) - 0.5) }
                RoundIconButton(icon: "plus", filled: true, label: "More sleep") { set((v ?? d.prefs.sleepGoal - 0.5) + 0.5) }
            }
            HStack(alignment: .bottom, spacing: 7) {
                ForEach(week, id: \.self) { day in
                    let h = d.day(day).sleep ?? 0
                    VStack(spacing: 4) {
                        Text(d.day(day).sleep.map { $0.truncatingRemainder(dividingBy: 1) == 0 ? String(Int($0)) : String(format: "%.1f", $0) } ?? " ")
                            .font(Fonts.label(8)).foregroundStyle(t.muted)
                        RoundedRectangle(cornerRadius: 5, style: .continuous)
                            .fill(day == k ? t.accent : t.text.opacity(h > 0 ? 0.28 : 0.08))
                            .frame(height: max(6, 64 * h / 11))
                            .shadow(color: day == k ? t.accent.opacity(0.5) : .clear, radius: 6)
                        Text(DateKey.weekdayShort[DateKey.weekday(day) - 1].prefix(1)).font(Fonts.label(9)).foregroundStyle(t.muted)
                    }
                    .frame(maxWidth: .infinity)
                }
            }
            .frame(height: 96, alignment: .bottom)
            .overlay(alignment: .bottom) {
                if let avg {   // weekly average as a dashed line across the bars
                    Rectangle().stroke(style: StrokeStyle(lineWidth: 1.2, dash: [4, 3])).foregroundStyle(t.accent.opacity(0.8))
                        .frame(height: 0.1).offset(y: -(17 + 64 * avg / 11)).accessibilityLabel(String(format: "Average %.1f hours", avg))
                }
            }
        }
    }
    func set(_ v: Double) { model.updateDay(model.today) { $0.sleep = max(0, min(16, v)) } }
}

// MARK: Move

struct MoveCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        let k = model.today, goal = max(1, model.data.prefs.moveGoal)
        let mins = model.data.day(k).move.reduce(0, +)
        Card(title: "Move", icon: "figure.walk", trailing: { Text("goal \(goal) min") }) {
            HStack(spacing: 14) {
                ZStack {
                    Ring(progress: Double(mins) / Double(goal), lineWidth: 9)
                    VStack(spacing: -2) {
                        Text("\(mins)").font(Fonts.display(30)).contentTransition(.numericText())
                        Text("min").font(Fonts.label(9)).foregroundStyle(t.muted)
                    }
                }
                .frame(width: 92, height: 92)
                VStack(spacing: 8) {
                    WideButton(title: "+ 10", filled: true) { model.updateDay(k) { $0.move.append(10) } }
                    WideButton(title: "+ 5") { model.updateDay(k) { $0.move.append(5) } }
                    Button("Undo") { model.updateDay(k) { if !$0.move.isEmpty { $0.move.removeLast() } } }
                        .buttonStyle(.plain).font(Fonts.body(12)).foregroundStyle(t.muted)
                        .disabled(mins == 0)
                }
            }
        }
    }
}

struct WideButton: View {
    @Environment(\.theme) private var t
    let title: String
    var filled = false
    let action: () -> Void
    var body: some View {
        Button(action: action) {
            Text(title).font(Fonts.body(13, .bold))
                .foregroundStyle(filled ? t.onAccent : t.text)
                .frame(maxWidth: .infinity).padding(.vertical, 9)
                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(filled ? t.accent : t.faint))
                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(filled ? .clear : t.stroke))
                .shadow(color: filled ? t.accent.opacity(0.45) : .clear, radius: 10)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

// MARK: Habits

struct HabitsCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var editing: Habit?

    var body: some View {
        let k = model.today, habits = model.data.liveHabits
        let due = habits.filter { $0.isDue(on: k) }
        let week = (0..<7).map { DateKey.add($0, to: DateKey.weekStart(k)) }
        Card(title: "Habits", icon: "arrow.triangle.2.circlepath", trailing: {
            Text("\(due.filter { $0.doneDates.contains(k) }.count)/\(due.count) today")
        }) {
            ForEach(habits) { h in
                let isDue = h.isDue(on: k)
                HStack(spacing: 10) {
                    CheckCircle(done: h.doneDates.contains(k)) { model.toggleHabit(h.id, on: k) }
                    VStack(alignment: .leading, spacing: 1) {
                        Text(h.name).font(Fonts.body(13, .semibold)).foregroundStyle(isDue ? t.text : t.muted)
                        if h.days.count < 7 {
                            Text(h.days.map { DateKey.weekdayShort[$0 - 1] }.joined(separator: " ")).font(Fonts.body(10)).foregroundStyle(t.muted)
                        }
                    }
                    Spacer()
                    DotStrip(states: week.map { day in h.isDue(on: day) ? h.doneDates.contains(day) : nil },
                             highlight: week.firstIndex(of: k))
                    Text("\(h.streak(upTo: k))d").font(Fonts.label(10)).foregroundStyle(t.muted).frame(width: 30, alignment: .trailing)
                }
                .padding(.vertical, 2)
                .contentShape(Rectangle())
                .contextMenu {
                    Button("Edit…") { editing = h }
                    Button("Delete", role: .destructive) { model.delete(\.habits, h.id) }
                }
                .onTapGesture(count: 2) { editing = h }
            }
            EntryField(placeholder: "New habit — e.g. Stretch 5 minutes") { model.add(\.habits, Habit(name: $0)) }
        }
        .sheet(item: $editing) { HabitEditor(habit: $0) }
    }
}

struct HabitEditor: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State var habit: Habit
    var body: some View {
        EditorSheet(title: "Habit", onSave: {
            model.update(\.habits, habit.id) { $0.name = habit.name; $0.days = habit.days }
            dismiss()
        }, onDelete: { model.delete(\.habits, habit.id); dismiss() }) {
            TextField("Name", text: $habit.name)
            WeekdayPicker(days: $habit.days, label: "Counts on")
        }
    }
}

struct WeekdayPicker: View {
    @Environment(\.theme) private var t
    @Binding var days: [Int]
    var label: String
    var body: some View {
        LabeledContent(label) {
            HStack(spacing: 4) {
                ForEach(1...7, id: \.self) { d in
                    let on = days.contains(d)
                    Button(DateKey.weekdayShort[d - 1].prefix(2)) {
                        if on { days.removeAll { $0 == d } } else { days = (days + [d]).sorted() }
                    }
                    .buttonStyle(.plain)
                    .font(Fonts.label(11))
                    .frame(width: 34, height: 26)
                    .foregroundStyle(on ? t.onAccent : t.text)
                    .background(RoundedRectangle(cornerRadius: 7).fill(on ? t.accent : t.faint))
                }
            }
        }
    }
}

/// Common sheet chrome for editors.
struct EditorSheet<Content: View>: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.theme) private var t
    let title: String
    var onSave: () -> Void
    var onDelete: (() -> Void)? = nil
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(title).font(Fonts.display(26)).padding([.horizontal, .top], 20)
            Form { content }.formStyle(.grouped).scrollContentBackground(.hidden)
            HStack {
                if let onDelete { Button("Delete", role: .destructive, action: onDelete) }
                Spacer()
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Save", action: onSave).keyboardShortcut(.defaultAction).buttonStyle(.borderedProminent)
            }
            .padding(20)
        }
        .frame(width: 460)
        .background(t.bg)
    }
}

// MARK: Reading

struct ReadingCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        let k = model.today, goal = max(1, model.data.prefs.readingGoal)
        let pages = model.data.day(k).pages
        Card(title: "Reading", icon: "book.fill", trailing: { Text("\(goal) pages a day") }) {
            InlineField(placeholder: "What are you reading?", value: model.data.prefs.book, font: Fonts.body(15, .semibold)) { v in
                model.updatePrefs { $0.book = v }
            }
            HStack(alignment: .center) {
                BigNumber(value: "\(pages)", unit: "/\(goal) pages")
                Spacer()
            }
            Bar(progress: Double(pages) / Double(goal))
            HStack(spacing: 8) {
                RoundIconButton(icon: "minus", label: "One page less") { set(pages - 1) }
                RoundIconButton(icon: "plus", filled: true, label: "One page more") { set(pages + 1) }
                Spacer()
                Chip(text: "+5") { set(pages + 5) }
                Chip(text: "+10") { set(pages + 10) }
            }
        }
    }
    func set(_ v: Int) { model.updateDay(model.today) { $0.pages = max(0, min(2000, v)) } }
}

// MARK: Check-in

struct CheckInCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    let moods = ["😞", "🙁", "😐", "🙂", "😄"]
    var body: some View {
        let k = model.today, day = model.data.day(k)
        Card(title: "Check-in", icon: "heart.text.square.fill", trailing: { Text("10 seconds") }) {
            Text("MOOD").font(Fonts.label(9)).tracking(1.5).foregroundStyle(t.muted)
            HStack(spacing: 6) {
                ForEach(1...5, id: \.self) { i in
                    Button { model.updateDay(k) { $0.mood = $0.mood == i ? nil : i } } label: {
                        Text(moods[i - 1]).font(.system(size: 20))
                            .frame(maxWidth: .infinity).padding(.vertical, 6)
                            .background(RoundedRectangle(cornerRadius: 10).fill(day.mood == i ? t.accent.opacity(0.3) : t.faint))
                            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(day.mood == i ? t.accent : .clear))
                            .grayscale(day.mood == nil || day.mood == i ? 0 : 0.9)
                    }
                    .buttonStyle(.plain).accessibilityLabel("Mood \(i) of 5")
                }
            }
            Text("ENERGY").font(Fonts.label(9)).tracking(1.5).foregroundStyle(t.muted)
            HStack(spacing: 6) {
                ForEach(1...5, id: \.self) { i in
                    Button { model.updateDay(k) { $0.energy = $0.energy == i ? nil : i } } label: {
                        RoundedRectangle(cornerRadius: 5)
                            .fill(i <= (day.energy ?? 0) ? t.accent : t.text.opacity(0.12))
                            .frame(height: 10 + CGFloat(i) * 4)
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.plain).accessibilityLabel("Energy \(i) of 5")
                }
            }
            .frame(height: 32, alignment: .bottom)
        }
    }
}

// MARK: The List

struct ListCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        let items = model.data.liveList
        let open = items.filter { !$0.done }.sorted { $0.createdAt < $1.createdAt }
        let done = items.filter(\.done)
        Card(title: "The List", icon: "list.bullet", trailing: { Text("\(open.count) open") }) {
            if items.isEmpty {
                Text("Things without a date land here.").font(Fonts.body(12)).foregroundStyle(t.muted)
            }
            ForEach(open + done) { it in
                HStack(spacing: 10) {
                    CheckCircle(done: it.done) { model.update(\.list, it.id) { $0.done.toggle() } }
                    Text(it.title).font(Fonts.body(13, .medium))
                        .strikethrough(it.done, color: t.muted).foregroundStyle(it.done ? t.muted : t.text)
                    Spacer()
                }
                .padding(.vertical, 2)
                .contextMenu {
                    Button("Schedule for today") {
                        model.add(\.items, PlanItem(title: it.title, date: model.today))
                        model.delete(\.list, it.id)
                    }
                    Button("Delete", role: .destructive) { model.delete(\.list, it.id) }
                }
            }
            HStack {
                EntryField(placeholder: "Add to the list") { model.add(\.list, ListItem(title: NLParser.capitalized($0))) }
                if !done.isEmpty {
                    Button("Clear done") { for d in done { model.delete(\.list, d.id) } }
                        .buttonStyle(.plain).font(Fonts.body(11)).foregroundStyle(t.muted)
                }
            }
        }
    }
}

// MARK: Streaks

struct StreaksCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @State private var confirmReset: Streak?
    var body: some View {
        let k = model.today
        Card(title: "Streaks", icon: "flame.fill", trailing: { Text("days since") }) {
            let streaks = model.data.liveStreaks
            if streaks.isEmpty {
                Text("Count the days since you quit something.").font(Fonts.body(12)).foregroundStyle(t.muted)
            }
            ForEach(streaks) { s in
                HStack(spacing: 12) {
                    Text("\(max(0, DateKey.daysBetween(s.start, k)))")
                        .font(Fonts.display(30)).foregroundStyle(t.accent).frame(minWidth: 40, alignment: .leading)
                    VStack(alignment: .leading, spacing: 1) {
                        Text(s.name).font(Fonts.body(13, .semibold))
                        Text("since \(DateKey.date(s.start)?.formatted(.dateTime.month(.abbreviated).day()) ?? s.start)")
                            .font(Fonts.body(10)).foregroundStyle(t.muted)
                    }
                    Spacer()
                    RoundIconButton(icon: "arrow.counterclockwise", size: 24, label: "Reset \(s.name)") { confirmReset = s }
                }
                .contextMenu { Button("Delete", role: .destructive) { model.delete(\.streaks, s.id) } }
            }
            EntryField(placeholder: "Quit something — e.g. No sugar") { model.add(\.streaks, Streak(name: NLParser.capitalized($0), start: k)) }
        }
        .confirmationDialog("Reset this streak to today?", isPresented: Binding(get: { confirmReset != nil }, set: { if !$0 { confirmReset = nil } })) {
            Button("Reset", role: .destructive) {
                if let s = confirmReset { model.update(\.streaks, s.id) { $0.start = k } }
            }
        }
    }
}

// MARK: One line a day

struct OneLineCard: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    var body: some View {
        let k = model.today, d = model.data
        let past = d.days.filter { $0.id < k && !$0.line.isEmpty }.sorted { $0.id > $1.id }
        let onThisDay = past.filter { $0.id.dropFirst(5) == k.dropFirst(5) }
        Card(title: "One line a day", icon: "pencil.line", trailing: { Text("\(past.count + (d.day(k).line.isEmpty ? 0 : 1)) written") }) {
            InlineField(placeholder: "One line about today…", value: d.day(k).line, font: Fonts.body(15, .medium), multiline: true) { v in
                model.updateDay(k) { $0.line = v }
            }
            .padding(12)
            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(t.faint))
            ForEach((onThisDay + past.filter { !onThisDay.contains($0) }).prefix(3)) { log in
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Text(DateKey.date(log.id)?.formatted(onThisDay.contains(log) ? .dateTime.year() : .dateTime.month(.abbreviated).day()) ?? log.id)
                        .font(Fonts.label(10)).foregroundStyle(onThisDay.contains(log) ? t.accent : t.muted).frame(width: 54, alignment: .leading)
                    Text(log.line).font(Fonts.body(12)).foregroundStyle(t.text.opacity(0.8)).lineLimit(2)
                }
            }
        }
    }
}
