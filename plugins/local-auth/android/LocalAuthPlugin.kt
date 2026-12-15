package dev.nilk.plugins.localauth

import android.app.Activity
import android.app.KeyguardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.hardware.fingerprint.FingerprintManager
import android.os.Build
import android.os.CancellationSignal
import dev.nilk.NilkCall
import dev.nilk.NilkPlugin
import dev.nilk.NilkPluginHost

/**
 * nilk-local-auth on Android: the platform's BiometricPrompt (Android 9+),
 * with strong (class 3) biometrics only. The device credential is offered
 * through the prompt where it can (Android 10+), and through the keyguard's
 * "confirm your PIN" screen otherwise.
 *
 * The prompt is the platform's, not AndroidX's: NilkActivity is a plain
 * Activity, and AndroidX's prompt needs a FragmentActivity.
 */
class LocalAuthPlugin : NilkPlugin {
    override val channel = "nilk.local_auth"
    private lateinit var host: NilkPluginHost

    /** The authenticate call being answered. */
    private var waiting: NilkCall? = null

    private val keyguard
        get() = host.context.getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager

    override fun attach(host: NilkPluginHost) {
        this.host = host
    }

    // Calls arrive on the main thread, where the prompt must be shown.
    override fun onCall(call: NilkCall) {
        when (call.method) {
            "capabilities" -> call.success(
                mapOf(
                    "biometrics" to sensors(),
                    "enrolled" to (strongStatus() == Status.READY),
                    "device_credential" to keyguard.isDeviceSecure,
                )
            )
            "authenticate" -> authenticate(call)
            else -> call.error("unimplemented", "nilk.local_auth has no ${call.method}")
        }
    }

    private fun sensors(): List<String> {
        val pm = host.context.packageManager
        val out = mutableListOf<String>()
        if (pm.hasSystemFeature(PackageManager.FEATURE_FINGERPRINT)) out += "fingerprint"
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            if (pm.hasSystemFeature(PackageManager.FEATURE_FACE)) out += "face"
            if (pm.hasSystemFeature(PackageManager.FEATURE_IRIS)) out += "iris"
        }
        return out
    }

    private enum class Status { READY, NOT_ENROLLED, NO_HARDWARE }

    /** Whether a strong biometric can be used now. */
    private fun strongStatus(): Status {
        val ctx = host.context
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val bm = ctx.getSystemService(BiometricManager::class.java) ?: return Status.NO_HARDWARE
            return when (bm.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG)) {
                BiometricManager.BIOMETRIC_SUCCESS -> Status.READY
                BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED -> Status.NOT_ENROLLED
                else -> Status.NO_HARDWARE
            }
        }
        if (Build.VERSION.SDK_INT == Build.VERSION_CODES.Q) {
            // Android 10's BiometricPrompt only takes strong biometrics.
            val bm = ctx.getSystemService(BiometricManager::class.java) ?: return Status.NO_HARDWARE
            @Suppress("DEPRECATION")
            return when (bm.canAuthenticate()) {
                BiometricManager.BIOMETRIC_SUCCESS -> Status.READY
                BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED -> Status.NOT_ENROLLED
                else -> Status.NO_HARDWARE
            }
        }
        if (Build.VERSION.SDK_INT == Build.VERSION_CODES.P) {
            // Android 9's prompt is for fingerprints.
            @Suppress("DEPRECATION")
            val fm = ctx.getSystemService(FingerprintManager::class.java) ?: return Status.NO_HARDWARE
            @Suppress("DEPRECATION")
            return when {
                !fm.isHardwareDetected -> Status.NO_HARDWARE
                !fm.hasEnrolledFingerprints() -> Status.NOT_ENROLLED
                else -> Status.READY
            }
        }
        // Before Android 9 there is no system prompt to use.
        return Status.NO_HARDWARE
    }

    private fun authenticate(call: NilkCall) {
        if (waiting != null) return call.error("busy", "a prompt is already showing")
        val activity = host.activity ?: return call.error("unavailable", "no activity to show it from")
        val title = call.arg<String>("title")
        val subtitle = call.arg<String?>("subtitle")
        val cancelLabel = call.arg<String?>("cancel_label") ?: "Cancel"
        val allowCredential = call.arg<Boolean>("allow_device_credential")
        val secure = keyguard.isDeviceSecure
        val status = strongStatus()

        when {
            status == Status.READY && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P ->
                showPrompt(call, activity, title, subtitle, cancelLabel, allowCredential && secure, biometric = true)
            allowCredential && secure && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R ->
                showPrompt(call, activity, title, subtitle, cancelLabel, credential = true, biometric = false)
            allowCredential && secure -> confirmCredential(call, activity, title, subtitle)
            status == Status.NOT_ENROLLED -> call.error("not_enrolled", "no biometric enrolled")
            // No usable biometric hardware, and no credential to fall back to.
            allowCredential -> call.error("not_enrolled", "no PIN, pattern or password set")
            else -> call.error("unavailable", "no strong biometric on this device")
        }
    }

    private fun showPrompt(
        call: NilkCall,
        activity: Activity,
        title: String,
        subtitle: String?,
        cancelLabel: String,
        credential: Boolean,
        biometric: Boolean,
    ) {
        val executor = activity.mainExecutor
        val builder = BiometricPrompt.Builder(activity).setTitle(title)
        if (subtitle != null) builder.setSubtitle(subtitle)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            var allowed = 0
            if (biometric) allowed = allowed or BiometricManager.Authenticators.BIOMETRIC_STRONG
            if (credential) allowed = allowed or BiometricManager.Authenticators.DEVICE_CREDENTIAL
            builder.setAllowedAuthenticators(allowed)
        } else if (credential && Build.VERSION.SDK_INT == Build.VERSION_CODES.Q) {
            @Suppress("DEPRECATION")
            builder.setDeviceCredentialAllowed(true)
        }
        // With the device credential the system shows its own button; a
        // negative button is then not allowed.
        val ownButton = credential && Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q
        if (!ownButton) {
            builder.setNegativeButton(cancelLabel, executor) { _, _ ->
                finish { it.error("cancelled", "the user cancelled") }
            }
        }
        waiting = call
        try {
            // The system cancels the prompt itself when the app leaves the screen.
            builder.build().authenticate(CancellationSignal(), executor, object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    finish { it.success() }
                }

                override fun onAuthenticationError(code: Int, message: CharSequence) {
                    finish { it.error(errorCode(code), message.toString()) }
                }
                // onAuthenticationFailed: one wrong finger or face; the
                // prompt stays up for another try.
            })
        } catch (e: RuntimeException) {
            // A builder the device rejects (an OEM quirk): nothing showed.
            finish { it.error("unavailable", e.toString()) }
        }
    }

    /** The keyguard's own "confirm your PIN" screen, before Android 11. */
    private fun confirmCredential(call: NilkCall, activity: Activity, title: String, subtitle: String?) {
        @Suppress("DEPRECATION")
        val intent = keyguard.createConfirmDeviceCredentialIntent(title, subtitle)
            ?: return call.error("not_enrolled", "no PIN, pattern or password set")
        waiting = call
        activity.startActivityForResult(intent, REQUEST)
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?): Boolean {
        if (requestCode != REQUEST) return false
        finish {
            if (resultCode == Activity.RESULT_OK) it.success()
            else it.error("cancelled", "the user cancelled")
        }
        return true
    }

    private fun finish(answer: (NilkCall) -> Unit) {
        val call = waiting ?: return
        waiting = null
        answer(call)
    }

    private fun errorCode(code: Int): String = when (code) {
        BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED,
        BiometricPrompt.BIOMETRIC_ERROR_CANCELED -> "cancelled"
        BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT -> "lockout"
        BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT_PERMANENT -> "lockout_permanent"
        BiometricPrompt.BIOMETRIC_ERROR_NO_BIOMETRICS,
        BiometricPrompt.BIOMETRIC_ERROR_NO_DEVICE_CREDENTIAL -> "not_enrolled"
        BiometricPrompt.BIOMETRIC_ERROR_HW_NOT_PRESENT,
        BiometricPrompt.BIOMETRIC_ERROR_HW_UNAVAILABLE,
        BiometricPrompt.BIOMETRIC_ERROR_SECURITY_UPDATE_REQUIRED -> "unavailable"
        else -> "failed" // timeout, unable to process, vendor errors
    }

    private companion object {
        const val REQUEST = 0x4e4c // "NL"
    }
}
