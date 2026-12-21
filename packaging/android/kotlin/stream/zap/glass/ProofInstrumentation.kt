package stream.zap.glass

import android.app.Instrumentation
import android.os.Bundle
import android.util.Log

class ProofInstrumentation : Instrumentation() {
    private var arguments = Bundle()

    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        this.arguments = arguments ?: Bundle()
        start()
    }

    override fun onStart() {
        super.onStart()
        val result = Bundle()
        try {
            val app = targetContext.applicationContext
            Glue.nativeInit(app, app.filesDir.absolutePath)
            val args = arguments.getString("args", "").split(" ").filter { it.isNotEmpty() }
            val output = Glue.cli(args.toTypedArray(), arguments.getString("stdin", ""))
            result.putString("stream", output)
        } catch (e: Throwable) {
            Log.e("zap-glass", "proof failed", e)
            result.putString("stream", "error: ${e.message}\n")
        }
        finish(0, result)
    }
}
