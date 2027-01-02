import Foundation
import UserNotifications

/// Item alarms as scheduled local notifications (Mac and iPhone). The next 14 days are kept scheduled (at most 60, under the
/// system's 64 limit) and rebuilt after every burst of edits. Actions: Done marks that day done, Snooze rings again in 10 min.
@MainActor
enum Alarms {
    static let prefix = "daylit.alarm."
    static let category = "daylit.alarm"
    private static var asked = false

    static func sync(_ model: AppModel) {
        let center = UNUserNotificationCenter.current()
        let due = Array(model.data.upcomingAlarms(after: Date()).prefix(60))
        center.getPendingNotificationRequests { pending in
            let ours = pending.map(\.identifier).filter { $0.hasPrefix(prefix) && !$0.hasPrefix(prefix + "snooze.") }
            center.removePendingNotificationRequests(withIdentifiers: ours)
        }
        guard !due.isEmpty else { return }
        let schedule = {
            for a in due {
                let c = UNMutableNotificationContent()
                c.title = a.item.title
                let time = a.item.time.map(DateKey.timeLabel) ?? "today"
                c.body = (a.item.alarm ?? 0) == 0 ? "Now · \(time)" : "In \(DateKey.durationLabel(a.item.alarm ?? 0)) · \(time)"
                c.sound = .default
                c.categoryIdentifier = category
                c.userInfo = ["id": a.item.id, "day": a.day]
                let parts = DateKey.cal.dateComponents([.year, .month, .day, .hour, .minute], from: a.at)
                let req = UNNotificationRequest(identifier: prefix + a.item.id + "." + a.day,
                                                content: c, trigger: UNCalendarNotificationTrigger(dateMatching: parts, repeats: false))
                center.add(req)
            }
        }
        if asked { schedule(); return }
        asked = true
        center.setNotificationCategories([UNNotificationCategory(identifier: category, actions: [
            UNNotificationAction(identifier: "done", title: "Done"),
            UNNotificationAction(identifier: "snooze", title: "Snooze 10 min"),
        ], intentIdentifiers: [])])
        center.requestAuthorization(options: [.alert, .sound, .badge]) { ok, _ in
            if ok { Task { @MainActor in schedule() } }
        }
    }

    /// Snooze: the same alarm again in 10 minutes.
    static func snooze(_ content: UNNotificationContent) {
        guard let c = content.mutableCopy() as? UNMutableNotificationContent else { return }
        c.body = "Snoozed · " + c.body
        let id = prefix + "snooze." + UUID().uuidString
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: id, content: c,
                                                                     trigger: UNTimeIntervalNotificationTrigger(timeInterval: 600, repeats: false)))
    }
}

/// Shows alarms while the app is in front too, and handles Done / Snooze.
final class AlarmDelegate: NSObject, UNUserNotificationCenterDelegate {
    weak var model: AppModel?
    func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        [.banner, .list, .sound]
    }
    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        let content = response.notification.request.content
        let info = content.userInfo
        await MainActor.run {
            switch response.actionIdentifier {
            case "done":
                if let id = info["id"] as? String, let day = info["day"] as? String, let m = model,
                   m.data.items.first(where: { $0.id == id })?.isDone(on: day) == false { m.toggleItem(id, on: day) }
            case "snooze": Alarms.snooze(content)
            default: break
            }
        }
    }
}
