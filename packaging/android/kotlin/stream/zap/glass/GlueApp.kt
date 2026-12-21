package stream.zap.glass

import android.app.Application

class GlueApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Glue.nativeInit(this, filesDir.absolutePath)
    }
}
