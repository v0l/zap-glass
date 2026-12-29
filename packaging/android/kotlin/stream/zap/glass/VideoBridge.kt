package stream.zap.glass

import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import java.io.File

object VideoBridge {
    private fun <T> reading(source: String, read: (MediaMetadataRetriever) -> T): T {
        val retriever = MediaMetadataRetriever()
        try {
            if (source.startsWith("https://") || source.startsWith("http://")) {
                retriever.setDataSource(source, HashMap<String, String>())
            } else {
                retriever.setDataSource(source)
            }
            return read(retriever)
        } finally {
            retriever.release()
        }
    }

    @JvmStatic
    fun probe(source: String): String = answer {
        reading(source) { from ->
            put("width", from.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH)?.toLongOrNull() ?: 0L)
            put("height", from.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT)?.toLongOrNull() ?: 0L)
            put("rotation", from.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION)?.toLongOrNull() ?: 0L)
            put("duration_ms", from.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0L)
        }
    }

    @JvmStatic
    fun poster(source: String, target: String, atMicros: Long, quality: Int): String = answer {
        reading(source) { from ->
            val frame = from.getFrameAtTime(atMicros, MediaMetadataRetriever.OPTION_CLOSEST)
                ?: from.frameAtTime
            checkNotNull(frame) { "that video has no frames" }
            try {
                File(target).outputStream().use { out ->
                    check(frame.compress(Bitmap.CompressFormat.JPEG, quality, out)) { "the thumbnail was not written" }
                }
            } finally {
                frame.recycle()
            }
        }
    }
}
