<template>
  <vue-recaptcha v-if="sitekey" ref="vueRecaptcha"
                 @verify="emitVerify"
                 @error="emitError"
                 @expired="emitExpired"
                 :sitekey="sitekey">
    <button hidden/>
  </vue-recaptcha>
</template>

<script>
import VueRecaptcha from 'vue-recaptcha';

export default {
  name: "ReCaptcha",
  components: {
    VueRecaptcha
  },
  props: {
    value: String
  },
  data() {
    return {
      callback: null
    }
  },
  computed: {
    // Sentinel sent to the API when captcha is disabled; the server ignores it while
    // `auth.captcha.enabled=false`, and the pages' notVerify guards stop looping.
    disabledToken() {
      return "no-captcha";
    },
    sitekey() {
      // Without a site key (e.g. captcha disabled on the server) the widget is not rendered
      // and an empty token is emitted, so the API keeps working in offline/private networks.
      return this.$cfg.recaptchaKey;
    }
  },
  methods: {
    reload() {
      if (!this.sitekey) {
        this.$emit('input', this.disabledToken);
        return;
      }
      this.$emit('input', null);
      this.$refs.vueRecaptcha.reset();
    },
    execute(callback) {
      if (!this.sitekey) {
        this.$emit('input', this.disabledToken);
        callback(this.disabledToken);
        return;
      }
      this.callback = (callback);
      this.$refs.vueRecaptcha.execute();
    },
    emitVerify(response) {
      this.$emit('input', response);
      this.$emit('verify', response);
      if (this.callback != null) {
        this.callback(response)
      }
    },
    emitExpired() {
      this.$emit('input', null);
      this.$emit('expired');
    },
    emitError() {
      this.$emit('input', null);
      this.$emit('error');
    }
  }, mounted() {
    this.$on("execute", this.execute);
    this.$on("reload", this.reload);
    if (!this.sitekey)
      this.$emit('input', this.disabledToken);
  },
}
</script>

<style>
.grecaptcha-badge{
  z-index: 1;
}
</style>
