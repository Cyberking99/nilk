import Foundation
import LocalAuthentication

/// nilk-local-auth on iOS: LocalAuthentication's Face ID, Touch ID or
/// Optic ID, falling back to the passcode when the app allows it. Needs
/// NSFaceIDUsageDescription in Info.plist (the plugin adds a default).
final class NilkLocalAuthPlugin: NilkPlugin {
    let channel = "nilk.local_auth"
    /// The context of the prompt showing, if any.
    private var showing: LAContext?

    func onCall(_ call: NilkCall) {
        switch call.method {
        case "capabilities":
            call.success(capabilities())
        case "authenticate":
            authenticate(call)
        default:
            call.error("unimplemented", "nilk.local_auth has no \(call.method)")
        }
    }

    private func capabilities() -> [String: Any] {
        let context = LAContext()
        var error: NSError?
        let enrolled = context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &error)
        // biometryType is set by canEvaluatePolicy, even when nothing is enrolled.
        var sensors: [String] = []
        switch context.biometryType {
        case .faceID: sensors.append("face")
        case .touchID: sensors.append("fingerprint")
        default:
            if #available(iOS 17.0, *), context.biometryType == .opticID { sensors.append("iris") }
        }
        let passcode = LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: nil)
        return ["biometrics": sensors, "enrolled": enrolled, "device_credential": passcode]
    }

    private func authenticate(_ call: NilkCall) {
        if showing != nil { return call.error("busy", "a prompt is already showing") }
        guard let title: String = call.arg("title") else {
            return call.error("invalid", "authenticate needs a title")
        }
        let subtitle: String? = call.arg("subtitle")
        let allowPasscode: Bool = call.arg("allow_device_credential") ?? false
        let context = LAContext()
        if let cancel: String = call.arg("cancel_label") { context.localizedCancelTitle = cancel }
        // Without the passcode, hide the "Enter Password" button.
        if !allowPasscode { context.localizedFallbackTitle = "" }
        let policy: LAPolicy = allowPasscode
            ? .deviceOwnerAuthentication : .deviceOwnerAuthenticationWithBiometrics

        var error: NSError?
        guard context.canEvaluatePolicy(policy, error: &error) else {
            let (code, message) = Self.code(error)
            return call.error(code, message)
        }
        showing = context
        context.evaluatePolicy(policy, localizedReason: subtitle ?? title) { ok, error in
            DispatchQueue.main.async {
                self.showing = nil
                if ok { return call.success() }
                let (code, message) = Self.code(error)
                call.error(code, message)
            }
        }
    }

    private static func code(_ error: Error?) -> (String, String) {
        guard let error = error as? LAError else {
            return ("failed", error?.localizedDescription ?? "authentication failed")
        }
        let message = error.localizedDescription
        switch error.code {
        case .userCancel, .appCancel, .systemCancel, .userFallback:
            return ("cancelled", message)
        case .biometryLockout:
            return ("lockout", message)
        case .biometryNotEnrolled, .passcodeNotSet:
            return ("not_enrolled", message)
        case .biometryNotAvailable, .notInteractive:
            return ("unavailable", message)
        default:
            return ("failed", message) // authenticationFailed, invalidContext, ..
        }
    }
}
