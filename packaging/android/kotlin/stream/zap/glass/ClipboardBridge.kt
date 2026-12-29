package stream.zap.glass

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context

object ClipboardBridge {
    @JvmStatic
    fun set(context: Context, text: String): String = answer {
        val board = context.getSystemService(ClipboardManager::class.java)
        checkNotNull(board) { "this device has no clipboard" }
        board.setPrimaryClip(ClipData.newPlainText("zap.stream", text))
    }
}
