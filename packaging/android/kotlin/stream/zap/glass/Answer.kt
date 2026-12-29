package stream.zap.glass

import android.util.Log
import org.json.JSONObject

internal fun answer(fill: JSONObject.() -> Unit): String {
    val out = JSONObject()
    try {
        out.fill()
    } catch (e: Exception) {
        Log.e("zap-glass", "bridge call failed", e)
        out.put("error", e.message ?: e.javaClass.simpleName)
    }
    return out.toString()
}
