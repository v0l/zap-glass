package stream.zap.glass

import android.app.Application
import com.luminavideo.bridge.LuminaVideo

class GlueApp : Application() {
    override fun onCreate() {
        super.onCreate()
        LuminaVideo.nativeLibrary = "zap_glass"
        LuminaVideo.useContext(this)
        Glue.nativeInit(this, filesDir.absolutePath)
    }
}
