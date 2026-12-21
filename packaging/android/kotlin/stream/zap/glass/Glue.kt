package stream.zap.glass

import android.content.Context

object Glue {
    init {
        System.loadLibrary("zap_glass")
    }

    @JvmStatic
    external fun nativeInit(context: Context, files: String)

    @JvmStatic
    external fun cli(args: Array<String>, stdin: String): String
}
