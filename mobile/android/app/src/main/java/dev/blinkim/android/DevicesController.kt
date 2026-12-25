package dev.blinkim.android

import dev.blinkim.android.ui.i18n.BlinkStrings
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.blink_ffi.FfiDeviceInfo

internal class DevicesController(
    private val scope: CoroutineScope,
    private val uiState: MutableStateFlow<BlinkUiState>,
    private val gatewayProvider: () -> BlinkEngineGateway?,
    private val strings: () -> BlinkStrings,
    private val onRefreshConversations: () -> Unit,
    private val onShowToast: (String) -> Unit,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
) {
    private val deviceRefreshLock = Any()

    fun refreshDevices(): Unit = synchronized(deviceRefreshLock) {
        val engine = gatewayProvider() ?: return
        runCatching { engine.listDiscoveredDevices() }.onSuccess { list ->
            uiState.update { it.copy(devices = list) }
        }
    }

    fun updateDeviceSearchQuery(query: String) {
        uiState.update { it.copy(deviceSearchQuery = query) }
    }

    fun connectManualAddress(ipPort: String) {
        val engine = gatewayProvider() ?: return
        val target = ipPort.trim()
        if (target.isEmpty()) return
        scope.launch(ioDispatcher) {
            if (isPairingQrUri(target)) {
                runCatching { engine.connectAndPairViaUri(target, true) }
                    .onSuccess {
                        refreshDevices()
                        onRefreshConversations()
                        onShowToast(strings().pairQrConnected)
                    }
                    .onFailure { err -> onShowToast(err.message ?: strings().pairQrInvalid) }
            } else {
                runCatching { engine.connectManualAddress(target) }
                    .onSuccess {
                        refreshDevices()
                        onShowToast("QUIC -> $target")
                    }
                    .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
            }
        }
    }

    fun openPairingQr(allowSelf: Boolean = uiState.value.pairingQrAllowSelf) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.createPairingQr(null, allowSelf) }
                .onSuccess { uri ->
                    uiState.update {
                        it.copy(
                            pairingQrUri = uri,
                            pairingQrAllowSelf = allowSelf,
                        )
                    }
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }

    fun dismissPairingQr() {
        val hadQr = uiState.value.pairingQrUri != null
        uiState.update { it.copy(pairingQrUri = null) }
        if (!hadQr) return
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.cancelPairingQr() }
        }
    }

    fun copyPairingUri(uri: String) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.writeClipboardText(uri) }
                .onSuccess { onShowToast(strings().pairQrUriCopied) }
                .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }

    fun pairViaScannedQrUri(rawUri: String): String? {
        val engine = gatewayProvider() ?: return strings().pairQrInvalid
        val trimmed = rawUri.trim()
        if (!isPairingQrUri(trimmed)) {
            return strings().pairQrInvalid
        }
        scope.launch(ioDispatcher) {
            runCatching { engine.connectAndPairViaUri(trimmed, true) }
                .onSuccess {
                    refreshDevices()
                    onRefreshConversations()
                    onShowToast(strings().pairQrConnected)
                }
                .onFailure { err -> onShowToast(err.message ?: strings().pairQrInvalid) }
        }
        return null
    }

    fun removeDevice(deviceId: ByteArray) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.removeDevice(deviceId) }
                .onSuccess {
                    uiState.update { state ->
                        state.copy(
                            devices = state.devices.filterNot { it.deviceId.contentEquals(deviceId) },
                            incomingPairing = state.incomingPairing?.takeUnless { it.deviceId.contentEquals(deviceId) },
                            outgoingPairing = state.outgoingPairing?.takeUnless { it.deviceId.contentEquals(deviceId) },
                            incomingSelfUpgrade = state.incomingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(deviceId) },
                            outgoingSelfUpgrade = state.outgoingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(deviceId) },
                            toastMessage = strings().toastDeviceRemoved,
                        )
                    }
                    refreshDevices()
                    onRefreshConversations()
                }
                .onFailure { onShowToast(strings().toastDeviceRemoveFailed) }
        }
    }

    fun startPairing(device: FfiDeviceInfo) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.startPairing(device.deviceId) }
                .onSuccess { pin ->
                    uiState.update {
                        it.copy(
                            outgoingPairing = OutgoingPairingState(
                                deviceId = device.deviceId,
                                nickname = device.nickname.ifBlank { device.shortFingerprint },
                                pin = pin,
                            )
                        )
                    }
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastPairFailed) }
        }
    }

    fun confirmPairing(deviceId: ByteArray, pin: String, markAsSelf: Boolean) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.confirmPairing(deviceId, pin.trim(), markAsSelf) }
                .onSuccess {
                    uiState.update { state ->
                        if (state.incomingPairing?.deviceId?.contentEquals(deviceId) == true) {
                            state.copy(incomingPairing = null, toastMessage = strings().toastPairSubmitted)
                        } else if (state.outgoingPairing?.deviceId?.contentEquals(deviceId) == true) {
                            state.copy(toastMessage = strings().toastPairSubmitted)
                        } else state
                    }
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastPairFailed) }
        }
    }

    fun dismissPairingDialogs() {
        val state = uiState.value
        val engine = gatewayProvider()
        listOfNotNull(state.incomingPairing?.deviceId, state.outgoingPairing?.deviceId).forEach { id ->
            runCatching { engine?.cancelPairing(id) }
        }
        uiState.update { it.copy(incomingPairing = null, outgoingPairing = null) }
    }

    fun requestSelfUpgrade(device: FfiDeviceInfo) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            val prev = uiState.value.outgoingSelfUpgrade?.deviceId
            if (prev != null && !prev.contentEquals(device.deviceId)) {
                runCatching { engine.cancelSelfUpgrade(prev) }
            }
            runCatching { engine.requestSelfUpgrade(device.deviceId) }
                .onSuccess {
                    uiState.update { state ->
                        val hadIncoming = state.incomingSelfUpgrade?.deviceId?.contentEquals(device.deviceId) == true
                        state.copy(
                            incomingSelfUpgrade = if (hadIncoming) null else state.incomingSelfUpgrade,
                            outgoingSelfUpgrade = if (hadIncoming) null else SelfUpgradePrompt(
                                deviceId = device.deviceId,
                                shortFingerprint = device.shortFingerprint,
                                nickname = device.nickname.ifBlank { device.shortFingerprint },
                            ),
                            toastMessage = strings().toastSelfUpgradeSent,
                        )
                    }
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastSelfUpgradeDeclined) }
        }
    }

    fun respondSelfUpgrade(deviceId: ByteArray, accept: Boolean) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.respondSelfUpgrade(deviceId, accept) }
                .onSuccess {
                    uiState.update { state ->
                        state.copy(
                            incomingSelfUpgrade = state.incomingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(deviceId) },
                            toastMessage = if (!accept) strings().toastSelfUpgradeDeclined else state.toastMessage,
                        )
                    }
                }
                .onFailure { err -> onShowToast(err.message ?: strings().toastSelfUpgradeDeclined) }
        }
    }

    fun cancelSelfUpgrade(deviceId: ByteArray) {
        val engine = gatewayProvider()
        scope.launch(ioDispatcher) {
            runCatching { engine?.cancelSelfUpgrade(deviceId) }
        }
        uiState.update { state ->
            state.copy(
                incomingSelfUpgrade = state.incomingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(deviceId) },
                outgoingSelfUpgrade = state.outgoingSelfUpgrade?.takeUnless { it.deviceId.contentEquals(deviceId) },
            )
        }
    }
}
