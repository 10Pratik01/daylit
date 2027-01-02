import SwiftUI
import UserNotifications

/// Daylit on iPhone / iPad: the same planner as the Mac app, with a tab bar at the bottom.
@main
struct DaylitApp: App {
    @State private var model = AppModel()
    @State private var tab: Tab = {
        #if DEBUG
        // PLANNER_TAB=week opens a tab at launch (simulator screenshots)
        if let v = ProcessInfo.processInfo.environment["PLANNER_TAB"], let t = Tab.allCases.first(where: { "\($0)" == v }) { return t }
        #endif
        return .today
    }()
    @Environment(\.scenePhase) private var phase
    private let alarmDelegate = AlarmDelegate()

    var body: some Scene {
        WindowGroup {
            PhoneRoot(tab: $tab)
                .environment(model)
                .environment(\.theme, model.theme)
                .preferredColorScheme(model.theme.isLight ? .light : .dark)
                .tint(model.theme.accent)
                .onAppear {
                    alarmDelegate.model = model
                    UNUserNotificationCenter.current().delegate = alarmDelegate
                    model.onSettled = { Alarms.sync($0) }
                    Alarms.sync(model)
                }
                .onChange(of: phase) { _, p in
                    if p == .active { model.now = Date(); model.reloadFromDisk() }
                    if p == .background { model.saveNow() }
                }
                .onOpenURL { url in if let t = Tab(rawValue: url.host() ?? "") { tab = t } }
        }
    }
}

struct PhoneRoot: View {
    @Environment(AppModel.self) private var model
    @Environment(\.theme) private var t
    @Binding var tab: Tab

    var body: some View {
        TabView(selection: $tab) {
            ForEach(Tab.allCases, id: \.self) { item in
                screen(item)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(Backdrop())
                    .foregroundStyle(t.text)
                    .tabItem { Label(item.title(model.data.planYear), systemImage: item.icon) }
                    .tag(item)
            }
        }
    }

    @ViewBuilder
    func screen(_ item: Tab) -> some View {
        switch item {
        case .today: TodayView()
        case .week: WeekView()
        case .habits: HabitsView()
        case .year: YearView()
        case .notes: NotesView()
        case .me: MeView()
        }
    }
}
